//! Bluetooth: on the bar, its rune, in the accent while a device is
//! connected and struck through while the adapter is off; on its panel,
//! the paired devices, which a click connects or disconnects, under a
//! switch that turns Bluetooth on or off, and the devices in reach, which a
//! click pairs, under a switch that looks for them.

mod bluez;

use std::cell::Cell;
use std::time::Duration;

use jiff::Zoned;
use renderer::{Point, Scene};

use super::icon_badge::{self, Corner, Inside};
use super::lines::{self, Line, ROW};
use super::sheet::{self, HEADER, SPACE, Sheet};
use super::{Align, Fit, Pen, Pressed, Widget, grown};
use crate::config;
use crate::icons::symbols::{Symbol, Symbols};
use crate::panel::Orientation;
use bluez::Bt;
pub(crate) use bluez::{changed, follow};

pub const NAME: &str = "bluetooth";

/// Along the bar at the shipped size: the rune, the room before the name,
/// and at either end.
const GAP: f32 = 5.0;
const ROOM: f32 = 6.0;
/// The most connected devices' badges on the rune's corner, as the sound
/// puts the apps on its speaker, each after the first peeking out to the
/// right of the one before it, by this share of its size.
const MOST_BADGES: usize = 3;
const PEEK: f32 = 0.72;
/// The panel at the shipped size: its width; a tile's title, and the room
/// under its last row; and under the last tile.
const WIDTH: f32 = 340.0;
const TITLE: f32 = 30.0;
const TILE_FOOT: f32 = 6.0;
const FOOT: f32 = 16.0;

#[derive(Clone, Debug, PartialEq)]
pub struct Bluetooth {
    size: f32,
    k: f32,
    /// The icons' box, which its picture on the bar fills.
    side: f32,
    /// Along the bar, before the zoom, what the first device's badge on the
    /// rune's corner reaches past it, and what each after it adds as it
    /// peeks out.
    badges: (f32, f32),
    /// The connected device's name after the rune on the bar.
    label: bool,
    /// In the settings, a made-up adapter where BlueZ has none, so that the
    /// widget has a look to show.
    stand_in: bool,
    /// Whether the panel started looking for devices, which it stops as it
    /// closes.
    looking: Cell<bool>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Hit {
    Power,
    Look,
    Device(usize),
}

/// Where the panel's tiles and rows are down, at the shipped size.
struct Layout {
    paired: (f32, f32),
    nearby: (f32, f32),
    rows: Vec<(Hit, f32, f32)>,
    bottom: f32,
}

/// The picture of a device of the kind BlueZ names by `icon`.
fn kind(icon: &str) -> Symbol {
    match icon {
        "audio-headset" | "audio-headphones" => Symbol::Headphones,
        "audio-card" | "audio-speakers" => Symbol::Speaker(2),
        "input-gaming" => Symbol::Gamepad,
        "input-keyboard" => Symbol::Keyboard,
        "input-mouse" | "input-tablet" => Symbol::Mouse,
        "phone" => Symbol::Phone,
        _ => Symbol::Bluetooth,
    }
}

/// How long a line of `text` is at `size`, guessed without the font, as
/// the bar is laid out without one.
fn text_w(text: &str, size: f32) -> f32 {
    text.chars().count() as f32 * size * 0.56
}

impl Bluetooth {
    pub fn new(
        settings: &config::BluetoothSettings,
        symbols: &Symbols,
        size: f32,
        fit: Fit,
    ) -> Self {
        Self {
            size,
            k: fit.scale(symbols.side.max(size * super::LINE)),
            side: symbols.side,
            badges: (
                icon_badge::overhang(symbols, symbols.side),
                icon_badge::size(symbols, symbols.side) * PEEK,
            ),
            label: settings.label && fit.orientation == Orientation::Horizontal,
            stand_in: false,
            looking: Cell::new(false),
        }
    }

    pub(crate) fn stand_in(&mut self) {
        self.stand_in = true;
    }

    pub(crate) fn across(&self) -> f32 {
        self.side.max(self.size * super::LINE) * self.k
    }

    fn g(&self, v: f32) -> f32 {
        grown(self.size, v)
    }

    /// BlueZ as read; standing in, the made-up adapter where none was, and
    /// for a widget no bar holds, whose reader rests.
    fn bt(&self) -> Option<Bt> {
        match self.read() {
            Some(Ok(b)) => Some(b),
            _ => self.stand_in.then(bluez::sample),
        }
    }

    fn read(&self) -> Option<Result<Bt, String>> {
        if self.stand_in && !bluez::followed() {
            return None;
        }
        bluez::bt()
    }

    /// Along the bar, before the zoom, what the badges of the connected
    /// devices reach past the rune: the first's overhang past its corner,
    /// and the others peeking out after it.
    fn stack(&self, b: &Bt) -> f32 {
        let n = b.connected().take(MOST_BADGES).count();
        if n == 0 {
            return 0.0;
        }
        let (overhang, peek) = self.badges;
        overhang + (n - 1) as f32 * peek
    }

    /// The name the bar shows after the rune: the connected device's.
    fn name(b: &Bt) -> Option<String> {
        b.connected().next().map(|d| d.name.clone())
    }

    fn layout(&self, b: &Bt) -> Layout {
        let mut rows = Vec::new();
        let paired: Vec<usize> = (0..b.devices.len())
            .filter(|&i| b.devices[i].paired)
            .collect();
        let near: Vec<usize> = (0..b.devices.len())
            .filter(|&i| !b.devices[i].paired)
            .collect();
        let tile = |rows: &mut Vec<(Hit, f32, f32)>, top: f32, switch: Hit, list: &[usize]| {
            rows.push((switch, top, TITLE));
            let mut y = top + TITLE;
            if b.powered() {
                for &i in list {
                    rows.push((Hit::Device(i), y, ROW));
                    y += ROW;
                }
            }
            if list.is_empty() || !b.powered() {
                y += ROW;
            }
            (top, y + TILE_FOOT)
        };
        let paired = tile(&mut rows, HEADER, Hit::Power, &paired);
        let nearby = tile(&mut rows, paired.1 + SPACE, Hit::Look, &near);
        Layout {
            paired,
            nearby,
            rows,
            bottom: nearby.1,
        }
    }

    fn hit(&self, b: &Bt, at: Point, p0: Point) -> Option<Hit> {
        let (x, y) = ((at.x - p0.x) / self.g(1.0), (at.y - p0.y) / self.g(1.0));
        if !(sheet::INSET..=WIDTH - sheet::INSET).contains(&x) {
            return None;
        }
        (self.layout(b).rows.into_iter())
            .find(|&(_, top, h)| y >= top && y < top + h)
            .map(|(hit, ..)| hit)
    }

    fn draw_card(
        &self,
        scene: &mut Scene,
        p0: Point,
        fade: f32,
        pointer: Option<Point>,
        pen: &mut Pen,
    ) {
        let mut s = Sheet::new(scene, pen, p0, self.size, fade).wide(WIDTH);
        let accent = s.pen.theme.primary;
        let (left, right) = (s.left(), s.right());
        let b = match (self.read(), self.stand_in) {
            (Some(Ok(b)), _) => b,
            (_, true) => bluez::sample(),
            (other, false) => {
                let why = match other {
                    Some(Err(_)) => "No Bluetooth service",
                    _ => "Looking for Bluetooth…",
                };
                s.header(Symbol::BluetoothOff, "Bluetooth", why, accent);
                return;
            }
        };
        let (symbol, subtitle) = match &b.adapter {
            None => (Symbol::BluetoothOff, "No adapter".to_owned()),
            Some(a) if !a.powered => (Symbol::BluetoothOff, format!("{} · off", a.name)),
            Some(a) => (Symbol::Bluetooth, format!("{} · on", a.name)),
        };
        s.header(symbol, "Bluetooth", &subtitle, accent);
        let lit = pointer.and_then(|at| self.hit(&b, at, p0));
        let l = self.layout(&b);
        let looking = b.adapter.as_ref().is_some_and(|a| a.discovering);
        for (title, (top, bottom), switch, on, empty) in [
            (
                "Devices",
                l.paired,
                Hit::Power,
                b.powered(),
                "No paired devices",
            ),
            (
                "Nearby",
                l.nearby,
                Hit::Look,
                looking,
                "Looking finds the devices in reach",
            ),
        ] {
            s.tile(left, right, top, bottom);
            s.tile_title(left, right, top, title, "");
            lines::draw_switch(&mut s, top, on, lit == Some(switch));
            let shown = (l.rows.iter())
                .any(|&(h, t, _)| matches!(h, Hit::Device(_)) && t > top && t < bottom);
            if !shown {
                let text = if b.powered() {
                    empty
                } else {
                    "Bluetooth is off"
                };
                let text = if switch == Hit::Look && looking && b.powered() {
                    "Nothing in reach yet"
                } else {
                    text
                };
                lines::draw_empty(&mut s, top + TITLE, text);
            }
        }
        for &(hit, top, h) in &l.rows {
            let Hit::Device(i) = hit else {
                continue;
            };
            let d = &b.devices[i];
            let detail = match (d.paired, d.connected) {
                (_, true) => "connected",
                (true, false) => "not connected",
                (false, _) => "a click pairs it",
            };
            let figure = d.battery.map_or_else(String::new, |p| format!("{p}%"));
            let line = Line {
                picture: kind(&d.icon),
                on: d.connected,
                name: &d.name,
                detail,
                figure: &figure,
            };
            lines::draw(&mut s, top, h, &line, accent, lit == Some(hit));
        }
    }
}

impl Widget for Bluetooth {
    fn name(&self) -> &'static str {
        NAME
    }

    /// None without BlueZ, as the tray takes none without apps.
    fn length(&self) -> f32 {
        let Some(b) = self.bt() else {
            return 0.0;
        };
        let name = (self.label).then(|| Self::name(&b)).flatten();
        let text = name.map_or(0.0, |n| GAP + text_w(&n, self.size));
        (self.side + 2.0 * ROOM + text + self.stack(&b)) * self.k
    }

    fn draw(&self, scene: &mut Scene, center: Point, pen: &mut Pen) {
        let Some(b) = self.bt() else {
            return;
        };
        let k = self.k;
        let side = self.side * k;
        let x0 = center.x - self.length() / 2.0 + ROOM * k;
        let name = (self.label).then(|| Self::name(&b)).flatten();
        // From the start, as the badges and the name come after it.
        let c = Point::new(x0 + side / 2.0, center.y);
        let theme = pen.theme;
        let connected = b.connected().next().is_some();
        let rest = pen.icons.rest(theme);
        let (symbol, ink) = match (b.powered(), connected) {
            (false, _) => (Symbol::BluetoothOff, rest.faded(0.5)),
            (true, true) => (Symbol::Bluetooth, theme.primary),
            (true, false) => (Symbol::Bluetooth, rest),
        };
        pen.icon(scene, symbol, c, side, ink);
        // Each connected device on the rune's corner, by its kind, the first
        // on top.
        let size = icon_badge::size(&pen.icons, side);
        let corner = icon_badge::corner(c, side, Corner::BottomRight);
        let color = icon_badge::color(pen, icon_badge::Kind::Device);
        let shown: Vec<&bluez::Device> = b.connected().take(MOST_BADGES).collect();
        for (i, d) in shown.iter().enumerate().rev() {
            let at = Point::new(corner.x + i as f32 * size * PEEK, corner.y);
            icon_badge::draw(scene, pen, at, side, Inside::Symbol(kind(&d.icon)), color);
        }
        if let Some(name) = name {
            let size = self.size * k;
            let x = x0 + side + GAP * k + self.stack(&b) * k;
            let at = Point::new(x, center.y - pen.capitals(0.0, size));
            pen.write(
                scene,
                &name,
                at,
                Align::Start,
                size,
                theme.on_surface.alpha(0.9),
            );
        }
    }

    fn show(&self, _now: &Zoned) -> String {
        match self.bt() {
            Some(b) if !b.powered() => "off".into(),
            Some(b) => {
                let names: Vec<String> = b.connected().map(|d| d.name.clone()).collect();
                if names.is_empty() {
                    "on".into()
                } else {
                    names.join(", ")
                }
            }
            None => "no Bluetooth".into(),
        }
    }

    fn panel_size(&self) -> (f32, f32) {
        let h = self.bt().map_or(HEADER, |b| self.layout(&b).bottom + FOOT);
        (self.g(WIDTH), self.g(h))
    }

    /// The devices connected, each by its picture and its battery, which
    /// the bar shows only as badges.
    fn hover(&self, _now: &Zoned) -> Option<super::Hover> {
        use super::hover::{Mark, Tone};
        let b = self.bt()?;
        if !b.powered() {
            return Some(super::Hover::lead(
                Mark::Symbol(Symbol::BluetoothOff),
                Tone::Faint,
                "Bluetooth",
                "off",
            ));
        }
        let battery = |d: &bluez::Device| d.battery.map_or_else(String::new, |p| format!("{p}%"));
        let mut connected = b.connected();
        let Some(first) = connected.next() else {
            return Some(super::Hover::lead(
                Mark::Symbol(Symbol::Bluetooth),
                Tone::Accent,
                "Bluetooth",
                "on",
            ));
        };
        let mut h = super::Hover::lead(
            Mark::Symbol(kind(&first.icon)),
            Tone::Accent,
            first.name.clone(),
            battery(first),
        );
        for d in connected {
            h = h.fact(
                Mark::Symbol(kind(&d.icon)),
                Tone::Second,
                d.name.clone(),
                battery(d),
            );
        }
        Some(h)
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

    fn press_panel(&self, at: Point, [p0, _]: [Point; 2]) -> Pressed {
        let Some(Ok(b)) = bluez::bt() else {
            return Pressed::Nothing;
        };
        let Some(a) = &b.adapter else {
            return Pressed::Nothing;
        };
        match self.hit(&b, at, p0) {
            Some(Hit::Power) => bluez::power(&a.path, !a.powered),
            Some(Hit::Look) if a.powered => {
                bluez::discover(&a.path, !a.discovering);
                self.looking.set(!a.discovering);
            }
            Some(Hit::Device(i)) => bluez::toggle(&b.devices[i]),
            _ => return Pressed::Nothing,
        }
        Pressed::Redraw
    }

    fn pressable(&self, at: Point, [p0, _]: [Point; 2]) -> bool {
        self.bt().is_some_and(|b| self.hit(&b, at, p0).is_some())
    }

    fn follows_pointer(&self) -> bool {
        true
    }

    /// Looking for devices costs the radio's time and other devices'
    /// bandwidth: it stops with the panel that started it.
    fn panel_closed(&self) {
        if self.looking.replace(false)
            && let Some(Ok(b)) = bluez::bt()
            && let Some(a) = b.adapter
        {
            bluez::discover(&a.path, false);
        }
    }

    fn next_change(&self, _now: &Zoned) -> Option<Duration> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;
    use crate::icons::symbols::{self, drawn};
    use crate::testing::with_pen;

    /// Standing in, on a bar along the top, its badges `share` of the rune
    /// across.
    fn badged(share: f32) -> Bluetooth {
        let config = Config::default();
        let mut symbols = Symbols::from_config(&config);
        symbols.badge_size = share;
        let fit = Fit::new(Orientation::Horizontal, config.bar.thickness);
        let mut b = Bluetooth::new(&config.bluetooth, &symbols, config.font.size, fit);
        b.stand_in();
        b
    }

    /// The widget leaves room along the bar for its devices' badges, and the
    /// first of them ends a tenth of the rune's ink short of it.
    #[test]
    fn a_larger_badge_reaches_further_past_the_icon() {
        let mut two = bluez::sample();
        two.devices[1].connected = true;
        let one = bluez::sample();
        for bt in [&one, &two] {
            let reach = |share| badged(share).stack(bt);
            let (small, shipped, large) = (reach(0.3), reach(0.5), reach(0.7));
            assert!(0.0 < small && small < shipped && shipped < large);
        }
        for share in [0.3, 0.7] {
            let b = badged(share);
            let (ring, icons) = drawn(|| {
                with_pen(|pen| {
                    pen.icons.badge_size = share;
                    b.draw(&mut Scene::new(), Point::new(200.0, 20.0), pen);
                    let side = b.side * b.k;
                    icon_badge::size(&pen.icons, side) / 2.0 + icon_badge::border(&pen.icons, side)
                })
            });
            let (rune, device) = (icons[0], icons[1]);
            assert_eq!(rune.symbol, Symbol::Bluetooth);
            assert_eq!(device.symbol, Symbol::Headphones);
            let reach = rune.center.x + rune.side / 2.0 + b.stack(&one) * b.k;
            let room = reach - (device.center.x + ring);
            let after = 0.1 * rune.side * symbols::INK;
            assert!((room - after).abs() < 1e-3, "{share}: {room} after");
        }
    }

    /// By the icon BlueZ names, which the panel's rows and the bar's badges
    /// both draw.
    #[test]
    fn a_bluetooth_device_s_kind_is_its_symbol() {
        for (icon, symbol) in [
            ("audio-headset", Symbol::Headphones),
            ("audio-headphones", Symbol::Headphones),
            ("audio-card", Symbol::Speaker(2)),
            ("input-gaming", Symbol::Gamepad),
            ("input-keyboard", Symbol::Keyboard),
            ("input-mouse", Symbol::Mouse),
            ("input-tablet", Symbol::Mouse),
            ("phone", Symbol::Phone),
            ("computer", Symbol::Bluetooth),
        ] {
            assert_eq!(kind(icon), symbol, "{icon}");
        }
    }
}
