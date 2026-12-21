//! The battery, as UPower has it: on the bar, a ring filled to its level
//! round a small battery filled as far, or round a bolt while it charges,
//! with the level, the time left or to full, or both beside it, as
//! `battery.level` and `battery.time` say, or the ring alone; the ring and
//! the text in the scheme's bad colour below `battery.alert` on battery,
//! and a battery struck through without UPower or a battery. On its panel,
//! the level with the charge limit marked, the last day as a graph, the
//! state, the power drawn, the battery's health and its limit, the power
//! mode's three stops, and the other devices' batteries.
//!
//! The bar's ring and the panel are the user's picks from sketches of
//! each, the ring whatever `widgets.meter_style` says. The charge limit is
//! only shown: setting it goes through polkit and changes how the firmware
//! charges.

mod panel;
#[cfg(test)]
mod tests;
mod upower;

use std::time::Duration;

use jiff::Zoned;
use renderer::{Point, RoundedRect, Scene};

use super::meter::{self, Paints, RING_PICTURE, RING_ROOM};
use super::sheet;
use super::{Align, Fit, Pen, Pressed, Widget, grown};
use crate::config::{self, MeterStyle};
use crate::fonts::{Family, Fonts};
use crate::icons::symbols::{BATTERY_INSIDE, Symbol, Symbols};
use crate::panel::Orientation;
use crate::units::{minutes, percent};
#[cfg(test)]
pub(crate) use upower::history_wanted;
use upower::{Battery as Read, Missing, State};
pub(crate) use upower::{changed, follow, follow_history};

pub const NAME: &str = "battery";

/// Along the bar at the shipped size: between the ring and the text, and
/// at either end.
const GAP: f32 = 4.0;
const ROOM: f32 = 6.0;
/// The texts the bar can show with the switches as they are, at their
/// widest, whose room it keeps whatever it shows, so that the bar's parts
/// don't move as the text changes. The time alone has the level stand in
/// where there is no time, so it keeps room for both.
fn widest(level: bool, time: bool) -> &'static [&'static str] {
    match (level, time) {
        (true, true) => &["100% 00:00"],
        (true, false) => &["100%"],
        (false, true) => &["00:00", "100%"],
        (false, false) => &[],
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Battery {
    size: f32,
    k: f32,
    /// The icons' box, which the ring goes round, and their line and unit
    /// in it, which the ring is drawn with.
    side: f32,
    line: f32,
    unit: f32,
    orientation: Orientation,
    /// The text's room along the bar, before the zoom: the widest it shows.
    text_w: f32,
    /// In percent, as `battery.alert` has it.
    alert: f32,
    level: bool,
    time: bool,
}

/// What the bar writes beside the ring: the level, as "79%", and the time
/// left or to full, as "3:42", each where its switch is on, the level
/// first. With the time alone, the level stands in where there is no time
/// to tell, as while the limit holds it; with neither, there is no text.
fn bar_text(b: &Read, level: bool, time: bool) -> Option<String> {
    let shown = percent(b.percentage / 100.0);
    let left = time_left(b).filter(|_| time).map(|(secs, _)| clock(secs));
    match (level, left) {
        (true, Some(left)) => Some(format!("{shown} {left}")),
        (true, None) => Some(shown),
        (false, Some(left)) => Some(left),
        (false, None) => time.then_some(shown),
    }
}

/// The seconds as hours and minutes, "3:42", rounded up, so that the last
/// minute reads 0:01 rather than 0:00.
fn clock(secs: u64) -> String {
    let m = secs.div_ceil(60);
    format!("{}:{:02}", m / 60, m % 60)
}

/// The seconds until it is empty or full, and which, as the state has it;
/// none where UPower can't tell, which it says with 0.
fn time_left(b: &Read) -> Option<(u64, &'static str)> {
    match b.state {
        State::Discharging if b.to_empty > 0 => Some((b.to_empty, "left")),
        State::Charging if b.to_full > 0 => Some((b.to_full, "to full")),
        _ => None,
    }
}

/// The level and what it is doing, in words: "79% · 3 h 42 min left",
/// or "Held at 80% to save the battery" while the limit holds it.
fn words(b: &Read) -> String {
    let level = percent(b.percentage / 100.0);
    if let Some((secs, which)) = time_left(b) {
        return format!("{level} · {} {which}", minutes(secs));
    }
    match (b.state, b.limit) {
        (State::PendingCharge, Some(l)) if l.on => {
            format!("Held at {}% to save the battery", l.end)
        }
        (State::Unknown, _) => level,
        (state, _) => format!("{level} · {}", state.words().to_lowercase()),
    }
}

/// Why there is no battery, as the hover and the panel say it.
fn missing_words(m: &Missing) -> &'static str {
    match m {
        Missing::NoBattery => "No battery",
        Missing::Unreachable(_) => "UPower can't be reached",
    }
}

impl Battery {
    pub fn new(
        settings: &config::BatterySettings,
        symbols: &Symbols,
        size: f32,
        fit: Fit,
        fonts: &mut Fonts,
    ) -> Self {
        let text_w = (widest(settings.level, settings.time).iter())
            .map(|t| fonts.measure(Family::Sans, t, size))
            .fold(0.0, f32::max)
            .ceil();
        let ring = symbols.side + 2.0 * RING_ROOM;
        let across = match fit.orientation {
            Orientation::Horizontal => ring.max(size * super::LINE),
            Orientation::Vertical => ring.max(text_w),
        };
        Self {
            size,
            k: fit.scale(across),
            side: symbols.side,
            line: symbols.line(symbols.side),
            unit: symbols.unit(symbols.side),
            orientation: fit.orientation,
            text_w,
            alert: settings.alert,
            level: settings.level,
            time: settings.time,
        }
    }

    pub(crate) fn across(&self) -> f32 {
        let ring = self.ring();
        match self.orientation {
            Orientation::Horizontal => ring.max(self.size * super::LINE) * self.k,
            Orientation::Vertical => ring.max(self.text_w) * self.k,
        }
    }

    fn g(&self, v: f32) -> f32 {
        grown(self.size, v)
    }

    /// The ring's room, before the zoom: the icons' box, and room round it.
    fn ring(&self) -> f32 {
        self.side + 2.0 * RING_ROOM
    }

    fn read(&self) -> Option<Read> {
        upower::battery()?.ok()
    }

    /// Below the alert level and drawing on the battery rather than on the
    /// mains, which would charge it back.
    fn low(&self, b: &Read) -> bool {
        b.percentage < self.alert
            && !matches!(
                b.state,
                State::Charging | State::PendingCharge | State::Full
            )
    }

    /// Whether the switches leave any text beside the ring.
    fn writes(&self) -> bool {
        self.level || self.time
    }

    /// The middles of the ring and of the text, the ring first along the
    /// bar, the ring's middle at `center` where there is no text.
    fn places(&self, center: Point) -> (Point, Point) {
        let (k, ring) = (self.k, self.ring() * self.k);
        let start = -self.length() / 2.0 + ROOM * k;
        match self.orientation {
            Orientation::Horizontal => {
                let x = center.x + start;
                let text = x + ring + (GAP + self.text_w / 2.0) * k;
                (
                    Point::new(x + ring / 2.0, center.y),
                    Point::new(text, center.y),
                )
            }
            Orientation::Vertical => {
                let y = center.y + start;
                let text = y + ring + (GAP + self.size * super::LINE / 2.0) * k;
                (
                    Point::new(center.x, y + ring / 2.0),
                    Point::new(center.x, text),
                )
            }
        }
    }
}

impl Widget for Battery {
    fn name(&self) -> &'static str {
        NAME
    }

    /// The same with a battery or without, and whatever the text, so that
    /// the bar keeps its layout; only the ring's where the switches leave
    /// no text, which would otherwise leave a hole in the bar.
    fn length(&self) -> f32 {
        let text = match self.orientation {
            _ if !self.writes() => 0.0,
            Orientation::Horizontal => GAP + self.text_w,
            Orientation::Vertical => GAP + self.size * super::LINE,
        };
        (2.0 * ROOM + self.ring() + text) * self.k
    }

    /// Nothing until UPower is first read, which a struck-through battery a
    /// moment before the level would only flash.
    fn draw(&self, scene: &mut Scene, center: Point, pen: &mut Pen) {
        let Some(read) = upower::battery() else {
            return;
        };
        let k = self.k;
        let (ring_at, text_at) = self.places(center);
        let theme = pen.theme;
        let rest = pen.icons.rest(theme);
        let b = match read {
            Ok(b) => b,
            Err(_) => {
                pen.icon(
                    scene,
                    Symbol::BatteryOff,
                    ring_at,
                    self.side * k,
                    rest.faded(0.5),
                );
                return;
            }
        };
        let low = self.low(&b);
        let (icon, fill, ink) = if low {
            (theme.bad, theme.bad, theme.bad)
        } else {
            (rest, theme.primary, theme.on_surface.alpha(0.9))
        };
        let share = b.percentage / 100.0;
        let half = self.ring() * k / 2.0;
        let room = [
            Point::new(ring_at.x - half, ring_at.y - half),
            Point::new(ring_at.x + half, ring_at.y + half),
        ];
        let lines = (self.line * k, self.unit * k);
        let paints = Paints { icon, fill };
        meter::draw(
            scene,
            MeterStyle::Ring,
            room,
            false,
            Some(share),
            lines,
            paints,
        );
        let side = self.side * k * RING_PICTURE;
        if b.state == State::Charging {
            pen.icon(scene, Symbol::Bolt, ring_at, side, icon);
        } else {
            pen.icon(scene, Symbol::Battery, ring_at, side, icon);
            // Only where the battery is tonish's own, whose inside is
            // where [`BATTERY_INSIDE`] says: a set's battery has a level
            // drawn in already, and the ring tells it.
            if pen.icons.set.draws_own(Symbol::Battery) {
                fill_inside(scene, ring_at, side, share, icon);
            }
        }
        let Some(text) = bar_text(&b, self.level, self.time) else {
            return;
        };
        let size = self.size * k;
        let at = Point::new(text_at.x, text_at.y - pen.capitals(0.0, size));
        pen.write(scene, &text, at, Align::Middle, size, ink);
    }

    fn show(&self, _now: &Zoned) -> String {
        match upower::battery() {
            Some(Ok(b)) => {
                let level = percent(b.percentage / 100.0);
                match time_left(&b) {
                    Some((secs, which)) => format!("{level} {} {which}", clock(secs)),
                    None => level,
                }
            }
            Some(Err(Missing::Unreachable(_))) => "no UPower".into(),
            _ => "no battery".into(),
        }
    }

    /// Where the other panels with a band have it, grown as the panel is.
    fn panel_button(&self) -> (f32, f32) {
        let (x, y) = sheet::PAIR_BUTTON;
        (self.g(x), self.g(y))
    }

    fn panel_size(&self) -> (f32, f32) {
        let h = (self.read()).map_or(sheet::BAND_ALONE, |b| panel::Layout::of(&b).bottom);
        (self.g(panel::WIDTH), self.g(h))
    }

    /// The level and the time in words, which the bar shows only as the
    /// ring and its figure.
    fn facts(&self, _now: &Zoned) -> Option<super::Facts> {
        use super::hover::{Mark, Tone};
        let b = match upower::battery() {
            Some(Ok(b)) => b,
            Some(Err(m)) => {
                let mark = Mark::Symbol(Symbol::BatteryOff);
                let why = missing_words(&m);
                return Some(super::Facts::lead(mark, Tone::Faint, "Battery", why));
            }
            None => return None,
        };
        let (symbol, tone) = match b.state {
            State::Charging => (Symbol::Bolt, Tone::Accent),
            _ if self.low(&b) => (Symbol::Battery, Tone::Bad),
            _ => (Symbol::Battery, Tone::Accent),
        };
        let level = percent(b.percentage / 100.0);
        let h = super::Facts::lead(Mark::Symbol(symbol), tone, "Battery", level);
        Some(match (time_left(&b), b.state, b.limit) {
            (Some((secs, which)), ..) => {
                let label = if which == "left" { "Left" } else { "To full" };
                h.fact(
                    Mark::Symbol(Symbol::Clock),
                    Tone::Second,
                    label,
                    minutes(secs),
                )
            }
            (None, State::PendingCharge, Some(l)) if l.on => h.fact(
                Mark::Symbol(Symbol::Lock),
                Tone::Second,
                "Held",
                format!("at {}% to save the battery", l.end),
            ),
            (None, state, _) => h.fact(Mark::Dot, Tone::Second, "State", state.words()),
        })
    }

    fn draw_panel(
        &self,
        scene: &mut Scene,
        [p0, _]: [Point; 2],
        fade: f32,
        pointer: Option<Point>,
        pen: &mut Pen,
    ) {
        panel::draw(scene, p0, self.size, fade, pointer, pen);
    }

    /// A stop of the power mode's switches to its mode, as `tonish msg
    /// powermode` does, on a thread, since the daemon takes a moment to
    /// answer, which a frame shouldn't wait for.
    fn press_panel(&self, at: Point, [p0, _]: [Point; 2], button: engine::Button) -> Pressed {
        if button != engine::Button::Left {
            return Pressed::Nothing;
        }
        let Some(b) = self.read() else {
            return Pressed::Nothing;
        };
        match panel::hit(&b, at, p0, self.size) {
            Some(mode) => {
                panel::switch(mode);
                Pressed::Redraw
            }
            None => Pressed::Nothing,
        }
    }

    fn pressable(&self, at: Point, [p0, _]: [Point; 2]) -> bool {
        self.read()
            .is_some_and(|b| panel::hit(&b, at, p0, self.size).is_some())
    }

    /// For the graph's column and the stops lit under the pointer.
    fn follows_pointer(&self) -> bool {
        true
    }

    fn next_change(&self, _now: &Zoned) -> Option<Duration> {
        None
    }
}

/// The inside of the battery drawn `side` square round `center`, filled
/// from its left to `share` of it in `color`.
fn fill_inside(scene: &mut Scene, center: Point, side: f32, share: f32, color: renderer::Rgba) {
    let [left, top, right, bottom] = BATTERY_INSIDE;
    let at = |v: f32| (v - 12.0) * side / 24.0;
    let (x0, x1) = (center.x + at(left), center.x + at(right));
    let w = (x1 - x0) * share.clamp(0.0, 1.0);
    if w <= 0.0 {
        return;
    }
    let r = (side / 24.0).min(w / 2.0);
    scene.push(RoundedRect {
        p0: Point::new(x0, center.y + at(top)),
        p1: Point::new(x0 + w, center.y + at(bottom)),
        radii: [r; 4],
        color,
    });
}

/// Has the widget show the tests' battery on its own, for the tests, whose
/// thread never starts.
#[cfg(test)]
pub(crate) fn stand_in() {
    upower::read_as(Some(Ok(upower::sample())));
}
