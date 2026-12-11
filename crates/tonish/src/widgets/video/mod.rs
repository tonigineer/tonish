//! The video on the bar: a screen with a play mark, lit while a video
//! plays, and a card that plays it. The card's top is the video, 16:9, cut
//! out of the card so that the inlay under it, which mpv draws into, shows
//! through; under it, the title and the time. A click on the video pauses
//! or resumes it. `tonish msg video play <link>` starts one, and closing
//! the card leaves its sound playing.
//!
//! The video shows through the card only once the card is fully open: the
//! inlay is square to the monitor and knows nothing of the card's shape,
//! so while the card grows, folds or moves to another widget, a dark box
//! stands in for it, which the popup draws.

mod mpv;
mod painter;
mod player;
#[cfg(test)]
pub(crate) mod stand_in;
#[cfg(test)]
mod tests;

use std::time::Duration;

use jiff::Zoned;
use renderer::{Circle, Cutout, Point, Rgba, RoundedRect, Scene};

use super::hover::{Mark, Tone};
use super::sheet::{self, INSET, Sheet};
use super::{Align, Facts, Fit, Pen, Pressed, Widget};
use crate::fonts::Family;
use crate::icons::symbols::{Symbol, Symbols};
use crate::units::playtime;

#[cfg(test)]
pub(crate) use player::Playing;
pub(crate) use player::{
    State, Status, changed, painter, pause, play, sound_only, status, stop, toggle_pause,
};

pub const NAME: &str = "video";

/// Along the bar at the shipped size, at either end of the symbol.
const ROOM: f32 = 6.0;

/// At the shipped size: the card's width, wider than a panel's, as a video
/// 260 wide is too small to watch; and down from the video's bottom, the
/// middles of the title's line and the time's, and the card's bottom.
const WIDTH: f32 = 480.0;
const TITLE: f32 = 24.0;
const TIME: f32 = 44.0;
const BOTTOM: f32 = 64.0;
/// The size of the title and of the time and the notes, at the shipped
/// size.
const TITLE_SIZE: f32 = 12.0;
const SMALL: f32 = 10.0;
/// The room the title keeps at its right for the card's button, which
/// sits on its line, level with it.
const BUTTON_ROOM: f32 = 30.0;
/// The tiles' radius, which the video's corners keep at the least, as the
/// one family the cards' boxes are.
const TILE_RADIUS: f32 = 10.0;

#[derive(Clone, Debug, PartialEq)]
pub struct Video {
    size: f32,
    k: f32,
    /// The icons' box, which its symbol on the bar fills.
    side: f32,
    /// The card's corners' radius, the largest of `panel.radius`.
    radius: f32,
}

impl Video {
    /// Its settings on the bar are its capsule and its look alone, which
    /// the bar gives it; `radius` is the cards' corners', which the video's
    /// follow.
    pub fn new(symbols: &Symbols, size: f32, fit: Fit, radius: [f32; 4]) -> Self {
        Self {
            size,
            k: fit.scale(symbols.side.max(size * super::LINE)),
            side: symbols.side,
            radius: radius.iter().fold(0.0f32, |a, &r| a.max(r)),
        }
    }

    pub(crate) fn across(&self) -> f32 {
        self.side.max(self.size * super::LINE) * self.k
    }

    fn g(&self, v: f32) -> f32 {
        super::grown(self.size, v)
    }

    /// The video's box on the card `rect`: 16:9, as wide as the card less
    /// its insets, at its top.
    fn screen(&self, [p0, _]: [Point; 2]) -> [Point; 2] {
        let (x0, x1) = (p0.x + self.g(INSET), p0.x + self.g(WIDTH - INSET));
        let y0 = p0.y + self.g(INSET);
        [
            Point::new(x0, y0),
            Point::new(x1, y0 + (x1 - x0) * 9.0 / 16.0),
        ]
    }

    /// Down from the card's top, at the shipped size, where the video ends.
    fn screen_bottom(&self) -> f32 {
        INSET + (WIDTH - 2.0 * INSET) * 9.0 / 16.0
    }

    /// The video's corners: the card's, less its inset, so that the two
    /// curves run alike, but never squarer than a tile's.
    fn corners(&self) -> f32 {
        (self.radius - self.g(INSET)).max(self.g(TILE_RADIUS))
    }
}

/// What the card says in place of the video, where it can't show one.
fn note(status: &Status) -> Option<&'static str> {
    match status {
        Status::Idle => Some("tonish msg video play <link>"),
        Status::NoMpv => Some("needs mpv (libmpv)"),
        Status::Playing(p) if p.state.error.is_some() => Some("could not play the link"),
        Status::Playing(p) if p.sound_only => Some("needs the GPU, playing the sound only"),
        Status::Playing(_) => None,
    }
}

/// Its time and length, as `1:42 / 6:05`, or its time alone before mpv
/// knows the length, as of a stream.
fn time(state: &State) -> String {
    let at = playtime(state.position as u64);
    match state.length {
        Some(length) => format!("{at} / {}", playtime(length as u64)),
        None => at,
    }
}

/// What `tonish msg video show` prints: the title and the time, or what
/// stands in their way.
pub(crate) fn shows() -> String {
    let status = status();
    match &status {
        Status::Idle => "nothing playing".into(),
        Status::Playing(p) if p.state.error.is_none() => {
            format!("{} {}", title(&p.state), time(&p.state))
        }
        _ => note(&status).unwrap_or_default().into(),
    }
}

/// What it says of a video that plays: its title, or its link until mpv
/// names it.
fn title(state: &State) -> &str {
    state.title.as_deref().unwrap_or(&state.link)
}

/// Whether it plays a video that shows, which a click on it pauses or
/// resumes.
fn showing(status: &Status) -> bool {
    note(status).is_none()
}

impl Widget for Video {
    fn name(&self) -> &'static str {
        NAME
    }

    fn length(&self) -> f32 {
        (self.side + 2.0 * ROOM) * self.k
    }

    fn draw(&self, scene: &mut Scene, center: Point, pen: &mut Pen) {
        let plays = matches!(
            status(),
            Status::Playing(p) if p.state.error.is_none() && !p.state.paused && !p.state.ended
        );
        let ink = match plays {
            true => pen.theme.primary,
            false => pen.icons.rest(pen.theme).faded(0.5),
        };
        pen.icon(scene, Symbol::Film, center, self.side * self.k, ink);
    }

    fn show(&self, _now: &Zoned) -> String {
        shows()
    }

    fn panel_size(&self) -> (f32, f32) {
        (self.g(WIDTH), self.g(self.screen_bottom() + BOTTOM))
    }

    /// Level with the title, under the video, which it would cover at the
    /// top, where every other card has it.
    fn panel_button(&self) -> (f32, f32) {
        (
            self.g(sheet::BUTTON.0),
            self.g(self.screen_bottom() + TITLE),
        )
    }

    fn draw_panel(
        &self,
        scene: &mut Scene,
        rect: [Point; 2],
        fade: f32,
        _pointer: Option<Point>,
        pen: &mut Pen,
    ) {
        let status = status();
        let [v0, v1] = self.screen(rect);
        let r = self.corners();
        let note = note(&status);
        let s = Sheet::new(scene, pen, rect[0], self.size, fade).wide(WIDTH);
        match (&status, note) {
            (Status::Playing(p), None) if fade >= 1.0 => {
                let cutout = Cutout {
                    p0: v0,
                    p1: v1,
                    radii: [r; 4],
                };
                s.scene.cut_out(p.id, cutout);
            }
            (_, None) => s.scene.push(RoundedRect {
                p0: v0,
                p1: v1,
                radii: [r; 4],
                color: Rgba::from_rgb(0, 0, 0, fade),
            }),
            (_, Some(note)) => {
                s.scene.push(RoundedRect {
                    p0: v0,
                    p1: v1,
                    radii: [r; 4],
                    color: s.ink(0.045),
                });
                let (size, ink) = (s.g(SMALL + 1.0), s.ink(0.5));
                let middle = Point::new((v0.x + v1.x) / 2.0, (v0.y + v1.y) / 2.0);
                let at = Point::new(middle.x, s.pen.capitals(middle.y, size));
                s.pen.write(s.scene, note, at, Align::Middle, size, ink);
            }
        }
        // Over the video, which shows under the card's surface: what a
        // click on it does, the pause's two bars or, at its end, the arrow
        // round that plays it again.
        if let Status::Playing(p) = &status
            && note.is_none()
            && (p.state.paused || p.state.ended)
        {
            let middle = Point::new((v0.x + v1.x) / 2.0, (v0.y + v1.y) / 2.0);
            s.scene.push(Circle {
                center: middle,
                r: s.g(24.0),
                color: Rgba::from_rgb(0, 0, 0, 0.55 * fade),
            });
            let white = Rgba::from_rgb(255, 255, 255, 0.92 * fade);
            if p.state.ended {
                s.pen
                    .icon(s.scene, Symbol::Restart, middle, s.g(24.0), white);
            } else {
                let (w, h, gap) = (s.g(5.0), s.g(18.0), s.g(5.0));
                for x in [middle.x - gap / 2.0 - w, middle.x + gap / 2.0] {
                    s.scene.push(RoundedRect {
                        p0: Point::new(x, middle.y - h / 2.0),
                        p1: Point::new(x + w, middle.y + h / 2.0),
                        radii: [s.g(1.5); 4],
                        color: white,
                    });
                }
            }
        }
        let bottom = self.screen_bottom();
        let room = s.right() - s.left() - s.g(BUTTON_ROOM);
        let (heading, under) = match &status {
            Status::Playing(p) => {
                let under = match (&p.state.error, p.state.ended, p.state.paused) {
                    (Some(e), _, _) => e.clone(),
                    (None, true, _) => format!("{} · ended", time(&p.state)),
                    (None, false, true) => format!("{} · paused", time(&p.state)),
                    (None, false, false) => time(&p.state),
                };
                (title(&p.state).to_owned(), under)
            }
            Status::NoMpv | Status::Idle => ("Nothing playing".to_owned(), String::new()),
        };
        let size = s.g(TITLE_SIZE);
        let heading = s.pen.fit_in(Family::Sans, &heading, room, size);
        let at = s.at(s.left(), bottom + TITLE);
        let at = Point::new(at.x, s.pen.capitals(at.y, size));
        let ink = s.ink(0.92);
        s.pen.write(s.scene, &heading, at, Align::Start, size, ink);
        let size = s.g(SMALL);
        let under = s.pen.fit_in(Family::Sans, &under, room, size);
        let at = s.at(s.left(), bottom + TIME);
        let at = Point::new(at.x, s.pen.capitals(at.y, size));
        let ink = s.ink(0.55);
        s.pen.write(s.scene, &under, at, Align::Start, size, ink);
    }

    fn press_panel(&self, at: Point, rect: [Point; 2], button: engine::Button) -> Pressed {
        if button != engine::Button::Left || !self.pressable(at, rect) {
            return Pressed::Nothing;
        }
        toggle_pause();
        Pressed::Redraw
    }

    fn pressable(&self, at: Point, rect: [Point; 2]) -> bool {
        showing(&status()) && sheet::inside(self.screen(rect), at)
    }

    /// The player's thread tells the shell when the time's second changes.
    fn next_change(&self, _now: &Zoned) -> Option<Duration> {
        None
    }

    fn facts(&self, _now: &Zoned) -> Option<Facts> {
        let mark = Mark::Symbol(Symbol::Film);
        let status = status();
        Some(match (&status, note(&status)) {
            (Status::Playing(p), _) if p.state.error.is_none() => {
                let tone = if p.state.paused || p.state.ended {
                    Tone::Faint
                } else {
                    Tone::Accent
                };
                Facts::lead(mark, tone, "Video", title(&p.state)).fact(
                    Mark::Dot,
                    Tone::Second,
                    "Time",
                    time(&p.state),
                )
            }
            (_, Some(note)) if !matches!(status, Status::Idle) => {
                Facts::lead(mark, Tone::Alert, "Video", note)
            }
            _ => Facts::lead(mark, Tone::Faint, "Video", "nothing playing"),
        })
    }
}
