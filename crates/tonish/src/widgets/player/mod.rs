//! What any program plays, such as a browser, Spotify or mpv, controlled
//! over MPRIS, the D-Bus interface they share: on the bar, the song's
//! cover, over a line for how far along it is; on its panel, the song with
//! a timeline and buttons, and every other player in a row under it. A
//! middle click pauses it, and the wheel goes to the next song or the one
//! before. With nothing playing or paused, it takes no room.
//!
//! The video widget is apart from it: that one plays videos itself.

mod choice;
mod cover;
mod panel;
mod players;
#[cfg(test)]
mod tests;

use std::cell::{Cell, RefCell};
use std::time::{Duration, Instant};

use jiff::Zoned;
use renderer::{Point, RoundedRect, Scene};

use super::hover::{Mark, Tone};
use super::sheet::Notches;
use super::{BarPress, Facts, Fit, Pen, Pressed, Widget};
use crate::icons::symbols::{Symbol, Symbols};
use crate::panel::Orientation;
use crate::units::playtime;
use panel::Drag;
use players::{Command, Player, current};
pub(crate) use players::{changed, follow};

pub const NAME: &str = "player";

/// At the shipped size: the room at either end along the bar, the room
/// between the cover and the line under it, the line's thickness, and how
/// round the cover's corners are.
const ROOM: f32 = 6.0;
const GAP: f32 = 1.0;
const LINE: f32 = 2.0;
const ROUND: f32 = 3.0;

/// How opaque all of it is while the song is paused.
const PAUSED: f32 = 0.5;

/// The least time between two songs the wheel goes to, so that a
/// touchpad's swipe, a run of notches, doesn't run through an album.
const SKIP: Duration = Duration::from_millis(300);

/// How long after what it shows was due to change it is drawn again, so
/// that a timer a hair early doesn't draw the same once more.
const LATE: Duration = Duration::from_millis(5);

#[derive(Clone, Debug, PartialEq)]
pub struct NowPlaying {
    size: f32,
    k: f32,
    /// The icons' box, which the cover fills.
    side: f32,
    orientation: Orientation,
    /// The scale of the surface its bar was last drawn on, by whose pixels
    /// the line grows.
    scale: Cell<f32>,
    wheel: Notches,
    /// When the wheel last went to another song.
    skipped: Cell<Option<Instant>>,
    /// Whether its panel is open, which shows the time by the second.
    open: Cell<bool>,
    /// The press that holds the timeline, and for a moment after its
    /// release, where it let go.
    drag: RefCell<Option<Drag>>,
}

/// `v` on the nearest whole physical pixel of a surface at `scale`.
fn snapped(v: f32, scale: f32) -> f32 {
    (v * scale).round() / scale
}

/// How many of a line's `pixels` the song of `player` is along at `now`,
/// with the part of the next; none where its length isn't known.
fn along(player: &Player, pixels: f32, now: Instant) -> Option<f32> {
    let share = player.position(now) / player.length?;
    Some(share as f32 * pixels)
}

impl NowPlaying {
    pub fn new(symbols: &Symbols, size: f32, fit: Fit) -> Self {
        let side = symbols.side;
        let across = match fit.orientation {
            Orientation::Horizontal => side + GAP + LINE,
            Orientation::Vertical => side,
        };
        Self {
            size,
            k: fit.scale(across),
            side,
            orientation: fit.orientation,
            scale: Cell::new(1.0),
            wheel: Notches::default(),
            skipped: Cell::new(None),
            open: Cell::new(false),
            drag: RefCell::new(None),
        }
    }

    /// The cover's width and the height of it and the line under it, which
    /// is under it on a bar down a side too.
    fn block(&self) -> (f32, f32) {
        (self.side * self.k, (self.side + GAP + LINE) * self.k)
    }

    pub(crate) fn across(&self) -> f32 {
        self.orientation.across(self.block())
    }

    /// The line's length in physical pixels.
    fn pixels(&self) -> f32 {
        (self.side * self.k * self.scale.get()).round().max(1.0)
    }

    /// How long until the line of `player` grows by a pixel.
    fn next_pixel(&self, player: &Player) -> Option<Duration> {
        let pixels = self.pixels();
        let at = along(player, pixels, Instant::now())?;
        if at >= pixels {
            return None;
        }
        let left = f64::from((at.floor() + 1.0 - at) / pixels) * player.length?;
        Duration::try_from_secs_f64(left / player.rate).ok()
    }
}

impl Widget for NowPlaying {
    fn name(&self) -> &'static str {
        NAME
    }

    /// None with nothing playing or paused, as the tray takes none without
    /// apps.
    fn length(&self) -> f32 {
        match current() {
            Some(_) => self.orientation.along(self.block()) + 2.0 * ROOM * self.k,
            None => 0.0,
        }
    }

    fn draw(&self, scene: &mut Scene, center: Point, pen: &mut Pen) {
        let Some(player) = current() else {
            return;
        };
        let (k, scale) = (self.k, pen.scale);
        self.scale.set(scale);
        let opacity = if player.plays() { 1.0 } else { PAUSED };
        let pixels = self.pixels();
        let side = pixels / scale;
        let (gap, thick) = (snapped(GAP * k, scale), snapped(LINE * k, scale));
        let at = along(&player, pixels, Instant::now());
        let high = side + at.map_or(0.0, |_| gap + thick);
        let x = snapped(center.x - side / 2.0, scale);
        let y = snapped(center.y - high / 2.0, scale);
        let corner = Point::new(x, y);
        let address = player.cover.as_deref();
        if !cover::draw(scene, pen, address, corner, side, ROUND * k, opacity) {
            let middle = Point::new(x + side / 2.0, y + side / 2.0);
            let ink = match player.plays() {
                true => pen.theme.primary,
                false => pen.icons.rest(pen.theme).faded(opacity),
            };
            pen.icon(scene, Symbol::Music, middle, side, ink);
        }
        let Some(at) = at else {
            return;
        };
        let top = y + side + gap;
        let mut line = |wide: f32, color| {
            scene.push(RoundedRect {
                p0: Point::new(x, top),
                p1: Point::new(x + wide, top + thick),
                radii: [thick.min(wide) / 2.0; 4],
                color,
            });
        };
        line(side, pen.theme.on_surface.alpha(0.25 * opacity));
        // By whole pixels, as it is drawn again only once it has grown by
        // one.
        let wide = at.floor() / scale;
        if wide > 0.0 {
            line(wide, pen.theme.primary.faded(opacity));
        }
    }

    fn show(&self, _now: &Zoned) -> String {
        current().map_or_else(|| NOTHING.into(), |p| says(&p))
    }

    fn panel_size(&self) -> (f32, f32) {
        self.card_size()
    }

    fn panel_button(&self) -> (f32, f32) {
        self.card_button()
    }

    fn draw_panel(
        &self,
        scene: &mut Scene,
        [p0, _]: [Point; 2],
        fade: f32,
        pointer: Option<Point>,
        pen: &mut Pen,
    ) {
        self.draw_card(scene, p0, fade, pointer, pen);
    }

    fn press_panel(&self, at: Point, [p0, _]: [Point; 2], button: engine::Button) -> Pressed {
        match button {
            engine::Button::Left => self.press_card(at, p0),
            _ => Pressed::Nothing,
        }
    }

    fn release_panel(&self) {
        self.let_go_of_timeline();
    }

    fn pressable(&self, at: Point, [p0, _]: [Point; 2]) -> bool {
        self.hit(at, p0).is_some()
    }

    fn follows_pointer(&self) -> bool {
        current().is_some()
    }

    fn panel_opened(&self) {
        self.open.set(true);
        if let Some(p) = current() {
            players::read_again(&p.owner);
        }
    }

    fn panel_closed(&self) {
        self.open.set(false);
        self.drag.take();
    }

    /// While a song plays: with the panel open, at its next second, which
    /// the panel writes, and else as the line on the bar grows by a pixel.
    fn next_change(&self, _now: &Zoned) -> Option<Duration> {
        let player = current().filter(|p| p.plays() && p.rate > 0.0)?;
        if !self.open.get() {
            return Some(self.next_pixel(&player)? + LATE);
        }
        let at = player.position(Instant::now());
        if player.length.is_some_and(|length| at >= length) {
            return None;
        }
        let left = (1.0 - at.fract()) / player.rate;
        Some(Duration::try_from_secs_f64(left).ok()? + LATE)
    }

    fn press_bar(&self, _along: f32, button: engine::Button) -> BarPress {
        if button != engine::Button::Middle {
            return BarPress::Usual;
        }
        if let Some(p) = current() {
            players::ask(&p, Command::PlayPause);
        }
        BarPress::Done
    }

    /// Down is the next song, as down a list.
    fn scroll(&self, steps: f32) {
        let whole = self.wheel.whole(f64::from(steps));
        let just = (self.skipped.get()).is_some_and(|at| at.elapsed() < SKIP);
        if whole == 0.0 || just {
            return;
        }
        let command = match whole > 0.0 {
            true => Command::Next,
            false => Command::Previous,
        };
        if let Some(p) = current() {
            players::ask(&p, command);
            self.skipped.set(Some(Instant::now()));
        }
    }

    /// The song's length rather than how far along it is, as no hover is
    /// drawn again by the second, and a time that stands still looks
    /// broken.
    fn facts(&self, _now: &Zoned) -> Option<Facts> {
        let p = current()?;
        let (tone, state) = match p.plays() {
            true => (Tone::Accent, "Playing"),
            false => (Tone::Faint, "Paused"),
        };
        let mut facts = Facts::lead(Mark::Symbol(Symbol::Music), tone, state, p.title);
        if !p.artist.is_empty() {
            facts = facts.fact(Mark::Dot, Tone::Second, "Artist", p.artist);
        }
        if let Some(length) = p.length {
            facts = facts.fact(Mark::Dot, Tone::Second, "Length", playtime(length as u64));
        }
        Some(facts.fact(Mark::Dot, Tone::Second, "Player", p.name))
    }
}

// ── Messages ─────────────────────────────────────────────────────────────────

/// What `tonish msg player` prints while nothing plays or is paused.
const NOTHING: &str = "nothing plays";

/// What `tonish msg player` prints of `p`: its title, its artist where it
/// has one, and whether it plays.
fn says(p: &Player) -> String {
    let state = if p.plays() { "playing" } else { "paused" };
    match p.artist.as_str() {
        "" => format!("{}, {state}", p.title),
        artist => format!("{}, {artist}, {state}", p.title),
    }
}

/// What a message asks of the player that shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Ask {
    PlayPause,
    Play,
    Pause,
    Next,
    Previous,
}

/// What `tonish msg player show` prints, whether a bar holds the widget or
/// not.
pub(crate) fn shows() -> String {
    players::reach().map_or_else(|| NOTHING.into(), |(p, _)| says(&p))
}

/// The answer to a message that asks the player that shows for `ask`,
/// whether a bar holds the widget or not: `ok` once it is asked, or why it
/// can't be.
pub(crate) fn ask(ask: Ask) -> String {
    let Some((player, connection)) = players::reach() else {
        return format!("error: {NOTHING}");
    };
    let (command, cannot) = match ask {
        Ask::Play if player.plays() => return "ok".into(),
        Ask::Pause if !player.plays() => return "ok".into(),
        Ask::PlayPause if player.plays() => (Command::PlayPause, "cannot be paused"),
        Ask::PlayPause => (Command::PlayPause, "cannot play on"),
        Ask::Play => (Command::Play, "cannot play on"),
        Ask::Pause => (Command::Pause, "cannot be paused"),
        Ask::Next => (Command::Next, "has no next song"),
        Ask::Previous => (Command::Previous, "has no previous song"),
    };
    if !player.can(&command) {
        return format!("error: {} {cannot}", player.name);
    }
    players::ask_on(connection, &player, command);
    "ok".into()
}

/// Has the widget show a song that plays, without a cover, for the tests,
/// whose thread never starts.
#[cfg(test)]
pub(crate) fn stand_in() {
    players::read_as(vec![players::sample()]);
}

/// As [`stand_in`], with the song paused, for the tests that compare two
/// drawings: the timeline of one that plays may move between them.
#[cfg(test)]
pub(crate) fn stand_in_paused() {
    players::read_as(vec![Player {
        status: players::Status::Paused,
        ..players::sample()
    }]);
}

/// As [`stand_in`], on a player that can't be asked anything.
#[cfg(test)]
pub(crate) fn stand_in_bound() {
    players::read_as(vec![Player {
        can: players::Can::default(),
        ..players::sample()
    }]);
}
