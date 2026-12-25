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

use super::icon_badge::{self, Inside};
use super::lines::{self, Line, ROW};
use super::sheet::{self, BAND, SPACE, Sheet};
use super::{Align, Fit, Pen, Pressed, Widget, grown};
use crate::config;
use crate::fonts::Family;
use crate::icons::symbols::{Symbol, Symbols};
use crate::panel::Orientation;
use bluez::Bt;
pub(crate) use bluez::{changed, follow};

pub const NAME: &str = "bluetooth";

/// Along the bar at the shipped size: the rune, the room before the name,
/// and at either end.
const GAP: f32 = 5.0;
const ROOM: f32 = 6.0;
/// The most connected devices' badges in the stack on the rune's corner,
/// as the sound puts the apps on its speaker.
const MOST_BADGES: usize = 3;
/// The panel at the shipped size: its width, as the other panels with two
/// figures have it; a tile's title, and the room under its last row; and
/// under the last tile.
const WIDTH: f32 = sheet::PAIR_WIDTH;
const TITLE: f32 = 30.0;
const TILE_FOOT: f32 = 6.0;
const FOOT: f32 = 16.0;

#[derive(Clone, Debug, PartialEq)]
pub struct Bluetooth {
    size: f32,
    k: f32,
    /// The icons' box, which its picture on the bar fills.
    side: f32,
    /// Along the bar, before the zoom, how far a stack of one device's
    /// badge, two and three reaches past the rune, before it and after it.
    reach: [(f32, f32); MOST_BADGES],
    orientation: Orientation,
    /// The connected device's name after the rune on the bar.
    label: bool,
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
            reach: std::array::from_fn(|i| {
                icon_badge::reach(symbols, symbols.side, fit.orientation, i + 1)
            }),
            orientation: fit.orientation,
            label: settings.label && fit.orientation == Orientation::Horizontal,
            looking: Cell::new(false),
        }
    }

    pub(crate) fn across(&self) -> f32 {
        self.side.max(self.size * super::LINE) * self.k
    }

    fn g(&self, v: f32) -> f32 {
        grown(self.size, v)
    }

    /// BlueZ, where it was read.
    fn bt(&self) -> Option<Bt> {
        bluez::bt()?.ok()
    }

    /// Along the bar, before the zoom, how far the badges of the connected
    /// devices reach past the rune, before it and after it.
    fn stack(&self, b: &Bt) -> (f32, f32) {
        match b.connected().take(MOST_BADGES).count() {
            0 => (0.0, 0.0),
            n => self.reach[n - 1],
        }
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
        let paired = tile(&mut rows, BAND, Hit::Power, &paired);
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
        let (face, big) = (Family::Sans.into(), s.g(sheet::PAIR_BIG));
        let b = match bluez::bt() {
            Some(Ok(b)) => b,
            other => {
                let why = match other {
                    Some(Err(_)) => "No Bluetooth service",
                    _ => "Looking for Bluetooth…",
                };
                s.band(
                    (Symbol::BluetoothOff, "Bluetooth", Some(why)),
                    &[],
                    face,
                    big,
                );
                return;
            }
        };
        let (symbol, subtitle) = match &b.adapter {
            None => (Symbol::BluetoothOff, "No adapter".to_owned()),
            Some(a) if !a.powered => (Symbol::BluetoothOff, format!("{} · off", a.name)),
            Some(a) => (Symbol::Bluetooth, format!("{} · on", a.name)),
        };
        let title = (symbol, "Bluetooth", Some(subtitle.as_str()));
        match figures(&b) {
            Some([(count, names), (battery, whose)]) => {
                let pair = [
                    ("Connected", count.as_str(), names.as_str(), accent),
                    (
                        "Battery",
                        battery.as_str(),
                        whose.as_str(),
                        s.pen.theme.secondary,
                    ),
                ];
                s.band(title, &pair, face, big);
            }
            None => s.band(title, &[], face, big),
        }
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

/// The band's figures, each with what says more under it: how many devices
/// are connected, over their names, or how many are paired where none is,
/// and the lowest battery among them, over whose it is. `None` without an
/// adapter, which the line under the title says.
fn figures(b: &Bt) -> Option<[(String, String); 2]> {
    if !b.adapter.as_ref()?.powered {
        let off = || ("–".to_owned(), "Bluetooth is off".to_owned());
        return Some([off(), off()]);
    }
    let connected: Vec<&bluez::Device> = b.connected().collect();
    let paired = b.devices.iter().filter(|d| d.paired).count();
    let names = match (connected.len(), paired) {
        (0, 0) => "none paired".to_owned(),
        (0, paired) => format!("{paired} paired"),
        _ => (connected.iter().map(|d| d.name.as_str()))
            .collect::<Vec<_>>()
            .join(", "),
    };
    let lowest = (connected.iter())
        .filter_map(|d| Some((d.battery?, d)))
        .min_by_key(|&(battery, _)| battery);
    let battery = match lowest {
        Some((battery, d)) => (format!("{battery}%"), d.name.clone()),
        None => ("–".to_owned(), "none reported".to_owned()),
    };
    Some([(connected.len().to_string(), names), battery])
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
        let (before, after) = self.stack(&b);
        (before + self.side + after + 2.0 * ROOM + text) * self.k
    }

    fn draw(&self, scene: &mut Scene, center: Point, pen: &mut Pen) {
        let Some(b) = self.bt() else {
            return;
        };
        let k = self.k;
        let side = self.side * k;
        let name = (self.label).then(|| Self::name(&b)).flatten();
        let (before, after) = self.stack(&b);
        // From the start along the bar, as the name comes after it, and in
        // the bar's middle across.
        let along = |middle: f32| {
            let start = middle - self.length() / 2.0 + ROOM * k;
            start + before * k + side / 2.0
        };
        let c = match self.orientation {
            Orientation::Horizontal => Point::new(along(center.x), center.y),
            Orientation::Vertical => Point::new(center.x, along(center.y)),
        };
        let theme = pen.theme;
        let connected = b.connected().next().is_some();
        let rest = pen.icons.rest(theme);
        let (symbol, ink) = match (b.powered(), connected) {
            (false, _) => (Symbol::BluetoothOff, rest.faded(0.5)),
            (true, true) => (Symbol::Bluetooth, theme.primary),
            (true, false) => (Symbol::Bluetooth, rest),
        };
        pen.icon(scene, symbol, c, side, ink);
        // Each connected device on the rune's corner, by its kind.
        let color = icon_badge::color(pen, icon_badge::Kind::Device);
        let badges = (b.connected().take(MOST_BADGES))
            .map(|d| (Inside::Symbol(kind(&d.icon)), color))
            .collect();
        icon_badge::stack(scene, pen, c, side, self.orientation, badges);
        if let Some(name) = name {
            let size = self.size * k;
            let x = c.x + side / 2.0 + (after + GAP) * k;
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
        let b = match bluez::bt() {
            Some(Ok(b)) => b,
            Some(Err(_)) => return "no BlueZ".into(),
            None => return "not read yet".into(),
        };
        match &b.adapter {
            None => "no adapter".into(),
            Some(a) if !a.powered => "off".into(),
            Some(_) => {
                let names: Vec<&str> = b.connected().map(|d| d.name.as_str()).collect();
                if names.is_empty() {
                    "on".into()
                } else {
                    format!("on: {}", names.join(", "))
                }
            }
        }
    }

    /// Where the other panels with two figures have it, grown as the panel
    /// is.
    fn panel_button(&self) -> (f32, f32) {
        let (x, y) = sheet::PAIR_BUTTON;
        (self.g(x), self.g(y))
    }

    fn panel_size(&self) -> (f32, f32) {
        let h = (self.bt()).map_or(sheet::BAND_ALONE, |b| self.layout(&b).bottom + FOOT);
        (self.g(WIDTH), self.g(h))
    }

    /// The devices connected, each by its picture and its battery, which
    /// the bar shows only as badges.
    fn facts(&self, _now: &Zoned) -> Option<super::Facts> {
        use super::hover::{Mark, Tone};
        let b = self.bt()?;
        if !b.powered() {
            return Some(super::Facts::lead(
                Mark::Symbol(Symbol::BluetoothOff),
                Tone::Faint,
                "Bluetooth",
                "off",
            ));
        }
        let battery = |d: &bluez::Device| d.battery.map_or_else(String::new, |p| format!("{p}%"));
        let mut connected = b.connected();
        let Some(first) = connected.next() else {
            return Some(super::Facts::lead(
                Mark::Symbol(Symbol::Bluetooth),
                Tone::Accent,
                "Bluetooth",
                "on",
            ));
        };
        let mut h = super::Facts::lead(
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

    fn press_panel(&self, at: Point, [p0, _]: [Point; 2], button: engine::Button) -> Pressed {
        if button != engine::Button::Left {
            return Pressed::Nothing;
        }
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

/// Has the widget show the tests' devices as BlueZ's, for the tests, whose
/// thread never starts.
#[cfg(test)]
pub(crate) fn stand_in() {
    bluez::read_as(Ok(bluez::sample()));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{BadgeCorner, Config};
    use crate::icons::symbols::{self, drawn};
    use crate::testing::with_pen;

    /// On a bar along the top, with the shipped icons as `set` leaves them
    /// and the tests' devices as BlueZ's.
    fn with_icons(set: impl FnOnce(&mut Symbols)) -> Bluetooth {
        on_a_bar(Orientation::Horizontal, set)
    }

    /// As [`with_icons`], on a bar of `orientation`.
    fn on_a_bar(orientation: Orientation, set: impl FnOnce(&mut Symbols)) -> Bluetooth {
        let config = Config::default();
        let mut symbols = Symbols::from_config(&config);
        set(&mut symbols);
        let fit = Fit::new(orientation, config.bar.thickness);
        stand_in();
        Bluetooth::new(&config.bluetooth, &symbols, config.font.size, fit)
    }

    const CORNERS: [BadgeCorner; 4] = [
        BadgeCorner::TopLeft,
        BadgeCorner::TopRight,
        BadgeCorner::BottomLeft,
        BadgeCorner::BottomRight,
    ];

    fn top(corner: BadgeCorner) -> bool {
        matches!(corner, BadgeCorner::TopLeft | BadgeCorner::TopRight)
    }

    /// What `b` draws round `center` by a pen with the badges on `corner`,
    /// and the icons among it.
    fn on_bar(b: &Bluetooth, center: Point, corner: BadgeCorner) -> (Scene, Vec<symbols::Drawn>) {
        drawn(|| {
            with_pen(|pen| {
                pen.icons.badge_corner = corner;
                let mut scene = Scene::new();
                b.draw(&mut scene, center, pen);
                scene
            })
        })
    }

    /// On a bar along the top, its badges `share` of the rune across, with
    /// the tests' devices as BlueZ's.
    fn badged(share: f32) -> Bluetooth {
        with_icons(|symbols| symbols.badge_size = share)
    }

    fn figure(figure: &str, under: &str) -> (String, String) {
        (figure.to_owned(), under.to_owned())
    }

    /// Their names under the count, and under the lowest battery whose it
    /// is; with none connected, how many are paired.
    #[test]
    fn bluetooth_s_band_counts_the_connected_devices_and_their_lowest_battery() {
        let mut b = bluez::sample();
        let one = [figure("1", "Headphones"), figure("80%", "Headphones")];
        assert_eq!(figures(&b), Some(one));
        b.devices[1].connected = true;
        b.devices[1].battery = Some(35);
        let two = [
            figure("2", "Headphones, Wireless Controller"),
            figure("35%", "Wireless Controller"),
        ];
        assert_eq!(figures(&b), Some(two));
        for d in &mut b.devices {
            d.connected = false;
        }
        let none = [figure("0", "2 paired"), figure("–", "none reported")];
        assert_eq!(figures(&b), Some(none));
    }

    #[test]
    fn a_device_without_a_battery_reports_none() {
        let mut b = bluez::sample();
        b.devices[0].battery = None;
        let [_, battery] = figures(&b).unwrap();
        assert_eq!(battery, figure("–", "none reported"));
        b.devices[1].connected = true;
        b.devices[1].battery = Some(60);
        let [_, battery] = figures(&b).unwrap();
        assert_eq!(
            battery,
            figure("60%", "Wireless Controller"),
            "the one that does"
        );
    }

    /// Without an adapter, the line under the title says so, and there are
    /// no figures.
    #[test]
    fn with_the_adapter_off_the_figures_say_so() {
        let mut b = bluez::sample();
        b.adapter.as_mut().unwrap().powered = false;
        let off = figure("–", "Bluetooth is off");
        assert_eq!(figures(&b), Some([off.clone(), off]));
        b.adapter = None;
        assert_eq!(figures(&b), None);
    }

    /// Before BlueZ is first read, as BlueZ has it, and when it can't be
    /// reached.
    #[test]
    fn show_says_whether_it_is_on_and_what_is_connected() {
        let config = Config::default();
        let symbols = Symbols::from_config(&config);
        let fit = Fit::new(Orientation::Horizontal, config.bar.thickness);
        let w = Bluetooth::new(&config.bluetooth, &symbols, config.font.size, fit);
        assert_eq!(w.show(&Zoned::now()), "not read yet");
        let shows = |bt| {
            bluez::read_as(bt);
            w.show(&Zoned::now())
        };
        let mut b = bluez::sample();
        assert_eq!(shows(Ok(b.clone())), "on: Headphones");
        b.devices[1].connected = true;
        let two = "on: Headphones, Wireless Controller";
        assert_eq!(shows(Ok(b.clone())), two);
        for d in &mut b.devices {
            d.connected = false;
        }
        assert_eq!(shows(Ok(b.clone())), "on");
        b.adapter.as_mut().unwrap().powered = false;
        assert_eq!(shows(Ok(b.clone())), "off");
        b.adapter = None;
        assert_eq!(shows(Ok(b)), "no adapter");
        let unknown = "org.freedesktop.DBus.Error.ServiceUnknown";
        assert_eq!(shows(Err(unknown.into())), "no BlueZ");
    }

    /// The band alone, with nothing under it.
    #[test]
    fn without_bluez_the_band_says_why() {
        let config = Config::default();
        let symbols = Symbols::from_config(&config);
        let fit = Fit::new(Orientation::Horizontal, config.bar.thickness);
        let w = Bluetooth::new(&config.bluetooth, &symbols, config.font.size, fit);
        for (failed, why) in [
            (None, "Looking for Bluetooth…"),
            (
                Some("org.freedesktop.DBus.Error.ServiceUnknown"),
                "No Bluetooth service",
            ),
        ] {
            if let Some(e) = failed {
                bluez::read_as(Err(e.into()));
            }
            sheet::assert_band_alone(&w, WIDTH, why);
        }
    }

    /// The widget leaves room along the bar for its devices' badges, and the
    /// first of them ends a tenth of the rune's ink short of it.
    #[test]
    fn a_larger_badge_reaches_further_past_the_icon() {
        let mut two = bluez::sample();
        two.devices[1].connected = true;
        let one = bluez::sample();
        for bt in [&one, &two] {
            let reach = |share| badged(share).stack(bt).1;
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
            let reach = rune.center.x + rune.side / 2.0 + b.stack(&one).1 * b.k;
            let room = reach - (device.center.x + ring);
            let after = 0.1 * rune.side * symbols::INK;
            assert!((room - after).abs() < 1e-3, "{share}: {room} after");
        }
    }

    /// Two devices connected, on every corner: the widget grows by what
    /// their badges reach on the corner's side alone, the first lies on
    /// the rune's corner and the second peeks out away from the rune, and
    /// they keep the room at the widget's end and a tenth of the ink from
    /// its end on that side.
    #[test]
    fn the_devices_stack_on_any_corner_and_the_widget_keeps_room_on_its_side() {
        let center = Point::new(200.0, 20.0);
        let mut two = bluez::sample();
        two.devices[1].connected = true;
        let mut none = bluez::sample();
        none.devices[0].connected = false;
        let corners = [
            BadgeCorner::TopLeft,
            BadgeCorner::TopRight,
            BadgeCorner::BottomLeft,
            BadgeCorner::BottomRight,
        ];
        for corner in corners {
            let b = with_icons(|symbols| symbols.badge_corner = corner);
            bluez::read_as(Ok(none.clone()));
            let alone = b.length();
            bluez::read_as(Ok(two.clone()));
            let (before, after) = b.stack(&two);
            let left = matches!(corner, BadgeCorner::TopLeft | BadgeCorner::BottomLeft);
            assert_eq!((before > 0.0, after > 0.0), (left, !left), "{corner:?}");
            assert_eq!(b.length(), alone + (before + after) * b.k, "{corner:?}");
            let (scene, icons) = drawn(|| {
                with_pen(|pen| {
                    pen.icons.badge_corner = corner;
                    let mut scene = Scene::new();
                    b.draw(&mut scene, center, pen);
                    scene
                })
            });
            let [rune, second, first] = icons[..] else {
                panic!("{corner:?}: {icons:?}");
            };
            assert_eq!(rune.symbol, Symbol::Bluetooth);
            let at = icon_badge::corner(rune.center, rune.side, corner);
            assert_eq!((first.symbol, first.center), (Symbol::Headphones, at));
            assert_eq!(second.center.y, at.y, "{corner:?}");
            let away = second.center.x - first.center.x;
            assert!(if left { away < 0.0 } else { away > 0.0 }, "{corner:?}");
            let surface = with_pen(|pen| pen.theme.surface);
            let rings = (scene.shapes.iter()).filter(|shape| shape.color() == surface);
            let (start, end) = rings.fold((f32::MAX, f32::MIN), |(a, b), shape| {
                let [p0, p1] = shape.bounds();
                (a.min(p0.x), b.max(p1.x))
            });
            let room = (ROOM + 0.1 * b.side * symbols::INK) * b.k;
            let half = b.length() / 2.0;
            let gap = if left {
                start - (center.x - half)
            } else {
                center.x + half - end
            };
            assert!((gap - room).abs() < 1e-3, "{corner:?}: {gap}");
        }
    }

    /// Two devices connected, on every corner: the first lies on the
    /// rune's corner and the second a peek further along the bar, down
    /// from a bottom corner and up from a top one, and neither to the side.
    #[test]
    fn down_a_side_the_devices_fan_along_the_bar_and_the_rune_stays_in_its_middle() {
        let center = Point::new(20.0, 200.0);
        let mut two = bluez::sample();
        two.devices[1].connected = true;
        for corner in CORNERS {
            let b = on_a_bar(Orientation::Vertical, |symbols| {
                symbols.badge_corner = corner;
            });
            bluez::read_as(Ok(two.clone()));
            let (_, icons) = on_bar(&b, center, corner);
            let [rune, second, first] = icons[..] else {
                panic!("{corner:?}: {icons:?}");
            };
            assert_eq!(rune.symbol, Symbol::Bluetooth);
            assert_eq!(rune.center.x, center.x, "{corner:?}");
            let at = icon_badge::corner(rune.center, rune.side, corner);
            assert_eq!((first.symbol, first.center), (Symbol::Headphones, at));
            assert_eq!(second.center.x, at.x, "{corner:?}");
            let away = second.center.y - first.center.y;
            assert!(
                if top(corner) { away < 0.0 } else { away > 0.0 },
                "{corner:?}"
            );
        }
    }

    /// The widget grows by what two devices' badges reach along the bar, on
    /// the corner's side alone, and they keep the room at the widget's end
    /// and a tenth of the ink from its end on that side.
    #[test]
    fn down_a_side_the_widget_is_as_long_as_its_devices_reach() {
        let center = Point::new(20.0, 200.0);
        let mut two = bluez::sample();
        two.devices[1].connected = true;
        let mut none = bluez::sample();
        none.devices[0].connected = false;
        for corner in CORNERS {
            let b = on_a_bar(Orientation::Vertical, |symbols| {
                symbols.badge_corner = corner;
            });
            bluez::read_as(Ok(none.clone()));
            let alone = b.length();
            bluez::read_as(Ok(two.clone()));
            let (before, after) = b.stack(&two);
            let top = top(corner);
            assert_eq!((before > 0.0, after > 0.0), (top, !top), "{corner:?}");
            assert_eq!(b.length(), alone + (before + after) * b.k, "{corner:?}");
            let (scene, _) = on_bar(&b, center, corner);
            let surface = with_pen(|pen| pen.theme.surface);
            let rings = (scene.shapes.iter()).filter(|shape| shape.color() == surface);
            let (start, end) = rings.fold((f32::MAX, f32::MIN), |(a, b), shape| {
                let [p0, p1] = shape.bounds();
                (a.min(p0.y), b.max(p1.y))
            });
            let room = (ROOM + 0.1 * b.side * symbols::INK) * b.k;
            let half = b.length() / 2.0;
            let gap = if top {
                start - (center.y - half)
            } else {
                center.y + half - end
            };
            assert!((gap - room).abs() < 1e-3, "{corner:?}: {gap}");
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
