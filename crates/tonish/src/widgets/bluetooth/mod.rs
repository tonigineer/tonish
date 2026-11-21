//! Bluetooth: on the bar, its rune, in the accent while a device is
//! connected and struck through while the adapter is off; on its panel,
//! the paired devices, which a click connects or disconnects, under a
//! switch that turns Bluetooth on or off, and the devices in reach, which a
//! click pairs, under a switch that looks for them.

mod bluez;

use std::cell::Cell;
use std::time::Duration;

use jiff::Zoned;
use renderer::{Point, RoundedRect, Scene};

use super::lines::{self, Line, ROW};
use super::sheet::{self, HEADER, SPACE, Sheet};
use super::sound::pictures::Picture;
use super::{Align, Fit, Pen, Pressed, Widget, grown};
use crate::config;
use crate::panel::Orientation;
use bluez::Bt;
pub(crate) use bluez::changed;

pub const NAME: &str = "bluetooth";

/// Along the bar at the shipped size: the rune, the room before the name,
/// and at either end.
const GAP: f32 = 5.0;
const ROOM: f32 = 6.0;
/// A connected device's badge on the rune's corner, as a share of the
/// rune's height, as the sound puts an app on its speaker; the most shown,
/// each after the first peeking out to the right of the one before it, by
/// this share of its size.
const BADGE: f32 = 0.62;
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
fn kind(icon: &str) -> Picture {
    match icon {
        "audio-headset" | "audio-headphones" => Picture::Headphones,
        "audio-card" | "audio-speakers" => Picture::Speaker(2),
        "input-gaming" => Picture::Gamepad,
        "input-keyboard" => Picture::Keyboard,
        "input-mouse" | "input-tablet" => Picture::Mouse,
        "phone" => Picture::Phone,
        _ => Picture::Bluetooth,
    }
}

/// How long a line of `text` is at `size`, guessed without the font, as
/// the bar is laid out without one.
fn text_w(text: &str, size: f32) -> f32 {
    text.chars().count() as f32 * size * 0.56
}

impl Bluetooth {
    pub fn new(settings: &config::BluetoothSettings, size: f32, fit: Fit) -> Self {
        Self {
            size,
            k: fit.scale(size * super::LINE),
            label: settings.label && fit.orientation == Orientation::Horizontal,
            stand_in: false,
            looking: Cell::new(false),
        }
    }

    pub(crate) fn stand_in(&mut self) {
        self.stand_in = true;
    }

    pub(crate) fn across(&self) -> f32 {
        self.size * super::LINE * self.k
    }

    /// How high its picture stands, as every widget's does.
    fn high(&self) -> f32 {
        self.size * super::PICTURE
    }

    /// Along the bar, the room its picture takes, the same whichever it
    /// shows, so that the widgets beside it stay where they are.
    fn slot(&self) -> f32 {
        super::sound::pictures::square(Picture::Bluetooth, self.high())
    }

    fn g(&self, v: f32) -> f32 {
        grown(self.size, v)
    }

    fn bt(&self) -> Option<Bt> {
        match bluez::bt() {
            Some(Ok(b)) => Some(b),
            _ => self.stand_in.then(bluez::sample),
        }
    }

    /// Along the bar, before the zoom, what the badges of the connected
    /// devices reach past the rune: the first's overhang past its corner,
    /// and the others peeking out after it.
    fn stack(&self, b: &Bt) -> f32 {
        let n = b.connected().take(MOST_BADGES).count();
        if n == 0 {
            return 0.0;
        }
        let high = self.high();
        let overhang = (0.42 + BADGE / 2.0) * high - self.slot() / 2.0 + 0.1 * high;
        overhang.max(0.0) + (n - 1) as f32 * BADGE * PEEK * high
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
        let size = self.size;
        let g = |v| grown(size, v);
        let b = match (bluez::bt(), self.stand_in) {
            (Some(Ok(b)), _) => b,
            (_, true) => bluez::sample(),
            (other, false) => {
                let why = match other {
                    Some(Err(_)) => "No Bluetooth service",
                    _ => "Looking for Bluetooth…",
                };
                let words = ("Bluetooth", why);
                heading(&mut s, p0, g, (left, right), Picture::BluetoothOff, words);
                return;
            }
        };
        let (picture, subtitle) = match &b.adapter {
            None => (Picture::BluetoothOff, "No adapter".to_owned()),
            Some(a) if !a.powered => (Picture::BluetoothOff, format!("{} · off", a.name)),
            Some(a) => (Picture::Bluetooth, format!("{} · on", a.name)),
        };
        heading(
            &mut s,
            p0,
            g,
            (left, right),
            picture,
            ("Bluetooth", &subtitle),
        );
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

/// The panel's heading, with `picture` on its badge.
fn heading(
    s: &mut Sheet,
    p0: Point,
    g: impl Fn(f32) -> f32,
    across: (f32, f32),
    picture: Picture,
    words: (&str, &str),
) {
    let (accent, fade, scale) = (s.pen.theme.primary, s.fade, s.pen.scale);
    let mark = |scene: &mut Scene, middle: Point, side: f32| {
        let px = (side * scale).round() as usize;
        let pixmap = super::sound::pictures::pixmap(picture, px, accent.faded(fade));
        let at = Point::new(middle.x - side / 2.0, middle.y - side / 2.0);
        scene.push(renderer::Bitmap::new(pixmap, at, scale, 1.0));
    };
    sheet::marked_heading(s.scene, s.pen, p0, g, across, mark, words, accent, fade);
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
        (self.slot() + 2.0 * ROOM + text + self.stack(&b)) * self.k
    }

    fn draw(&self, scene: &mut Scene, center: Point, pen: &mut Pen) {
        let Some(b) = self.bt() else {
            return;
        };
        let k = self.k;
        let side = self.slot() * k;
        let x0 = center.x - self.length() / 2.0 + ROOM * k;
        let name = (self.label).then(|| Self::name(&b)).flatten();
        // From the start, as the badges and the name come after it.
        let c = Point::new(x0 + side / 2.0, center.y);
        let theme = pen.theme;
        let connected = b.connected().next().is_some();
        let (picture, ink) = match (b.powered(), connected) {
            (false, _) => (Picture::BluetoothOff, theme.on_surface.alpha(0.45)),
            (true, true) => (Picture::Bluetooth, theme.primary),
            (true, false) => (Picture::Bluetooth, theme.on_surface.alpha(0.9)),
        };
        let px = (side * pen.scale).round() as usize;
        let pixmap = super::sound::pictures::pixmap(picture, px, ink);
        let at = Point::new(c.x - side / 2.0, c.y - side / 2.0);
        scene.push(renderer::Bitmap::new(pixmap, at, pen.scale, 1.0));
        // Each connected device on the rune's corner, by its kind, the first
        // on top: its outline in the accent, on a patch of the bar's colour
        // that keeps the rune's strokes out of it.
        let high = self.high() * k;
        let size = high * BADGE;
        let shown: Vec<&bluez::Device> = b.connected().take(MOST_BADGES).collect();
        for (i, d) in shown.iter().enumerate().rev() {
            let m = Point::new(c.x + high * 0.42 + i as f32 * size * PEEK, c.y + high * 0.3);
            let cut = size / 2.0 + high * 0.07;
            scene.push(RoundedRect {
                p0: Point::new(m.x - cut, m.y - cut),
                p1: Point::new(m.x + cut, m.y + cut),
                radii: [cut * 0.45; 4],
                color: theme.surface,
            });
            let s = size * 1.2;
            let px = (s * pen.scale).round() as usize;
            let pixmap = super::sound::pictures::pixmap(kind(&d.icon), px, theme.primary);
            let at = Point::new(m.x - s / 2.0, m.y - s / 2.0);
            scene.push(renderer::Bitmap::new(pixmap, at, pen.scale, 1.0));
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

    fn hover(&self, _now: &Zoned) -> Option<super::Hover> {
        use super::hover::{Mark, Tone};
        let b = self.bt()?;
        if !b.powered() {
            return Some(super::Hover::titled("Bluetooth is off"));
        }
        let mut h = super::Hover::titled("Bluetooth");
        for d in b.connected() {
            h = match d.battery {
                Some(p) => h.meter(
                    Mark::Dot,
                    Tone::Accent,
                    f32::from(p) / 100.0,
                    d.name.clone(),
                ),
                None => h.item(Mark::Dot, Tone::Accent, d.name.clone()),
            };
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
