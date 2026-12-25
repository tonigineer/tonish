//! The game mode on the bar: a gamepad, faint while it is off and in the
//! accent while it is on, with a dot on its corner while a game GameMode
//! runs is what keeps it on. A click turns it on or off, and a right click
//! opens its part of the settings, which holds everything it does: it has
//! no panel, as a few switches would only stand between the click and the
//! game mode.

use std::time::Duration;

use jiff::Zoned;
use renderer::{Point, Scene};

use super::hover::{Mark, Tone};
use super::icon_badge::{self, Inside};
use super::{BarPress, Facts, Fit, Pen, Widget};
use crate::gamemode::{self, By};
use crate::icons::symbols::{Symbol, Symbols};
use crate::panel::Orientation;

#[cfg(test)]
mod tests;

pub const NAME: &str = "gamemode";

/// Along the bar at the shipped size, at either end of the symbol.
const ROOM: f32 = 6.0;

#[derive(Clone, Debug, PartialEq)]
pub struct Gamemode {
    size: f32,
    k: f32,
    /// The icons' box, which its symbol on the bar fills.
    side: f32,
    /// Of its bar, along which a stack of badges fans out.
    orientation: Orientation,
}

impl Gamemode {
    /// Its settings on the bar are its capsule and its look alone, which
    /// the bar gives it.
    pub fn new(symbols: &Symbols, size: f32, fit: Fit) -> Self {
        Self {
            size,
            k: fit.scale(symbols.side.max(size * super::LINE)),
            side: symbols.side,
            orientation: fit.orientation,
        }
    }

    pub(crate) fn across(&self) -> f32 {
        self.side.max(self.size * super::LINE) * self.k
    }
}

impl Widget for Gamemode {
    fn name(&self) -> &'static str {
        NAME
    }

    fn length(&self) -> f32 {
        (self.side + 2.0 * ROOM) * self.k
    }

    fn draw(&self, scene: &mut Scene, center: Point, pen: &mut Pen) {
        let side = self.side * self.k;
        let by = gamemode::by();
        let ink = match by {
            None => pen.icons.rest(pen.theme).faded(0.5),
            Some(_) => pen.theme.primary,
        };
        pen.icon(scene, Symbol::Gamepad, center, side, ink);
        if by == Some(By::Games) {
            let dot = vec![(Inside::Nothing, pen.theme.secondary)];
            icon_badge::stack(scene, pen, center, side, self.orientation, dot);
        }
    }

    fn show(&self, _now: &Zoned) -> String {
        if gamemode::on() { "on" } else { "off" }.into()
    }

    fn panel_size(&self) -> (f32, f32) {
        (0.0, 0.0)
    }

    fn has_panel(&self) -> bool {
        false
    }

    fn draw_panel(&self, _: &mut Scene, _: [Point; 2], _: f32, _: Option<Point>, _: &mut Pen) {}

    fn next_change(&self, _now: &Zoned) -> Option<Duration> {
        None
    }

    /// The game mode is the shell's, which turns Do not disturb on with it,
    /// so a click asks the shell.
    fn press_bar(&self, _along: f32, button: engine::Button) -> BarPress {
        match button {
            engine::Button::Left => BarPress::Toggle,
            engine::Button::Right => BarPress::Settings,
            _ => BarPress::Usual,
        }
    }

    /// Whether it is on, and the game that keeps it on, which the bar
    /// shows only by the dot.
    fn facts(&self, _now: &Zoned) -> Option<Facts> {
        let mark = Mark::Symbol(Symbol::Gamepad);
        let h = match gamemode::by() {
            None => Facts::lead(mark, Tone::Faint, "Game mode", "off"),
            Some(_) => Facts::lead(mark, Tone::Accent, "Game mode", "on"),
        };
        Some(match gamemode::game() {
            Some(game) => h.fact(Mark::Dot, Tone::Second, "For GameMode", game),
            None => h,
        })
    }
}
