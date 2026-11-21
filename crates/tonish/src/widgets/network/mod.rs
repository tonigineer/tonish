//! The network: on the bar, the connection in use, wired or wireless with
//! its signal, or none, and a shield while a VPN is up; on its panel, the
//! wired, wireless and VPN connections, which a click brings up or down,
//! and where there is a Wi-Fi card, its radio and the networks in reach,
//! which a click joins.

mod nm;

use std::cell::Cell;
use std::time::Duration;

use jiff::Zoned;
use renderer::{Circle, Point, Scene};

use super::lines::{self, Line, ROW};
use super::sheet::{self, HEADER, SPACE, Sheet};
use super::sound::pictures::Picture;
use super::{Align, Fit, Pen, Pressed, Widget, grown};
use crate::config;
use crate::panel::Orientation;
pub(crate) use nm::changed;
use nm::{Kind, Net, State};

pub const NAME: &str = "network";

/// Along the bar at the shipped size: the picture, the room before the
/// name, and at either end.
const GAP: f32 = 5.0;
const ROOM: f32 = 6.0;
/// The panel at the shipped size: its width; a tile's title, and the room
/// under its last row; and under the last tile.
const WIDTH: f32 = 340.0;
const TITLE: f32 = 30.0;
const TILE_FOOT: f32 = 6.0;
const FOOT: f32 = 16.0;

#[derive(Clone, Debug, PartialEq)]
pub struct Network {
    size: f32,
    k: f32,
    orientation: Orientation,
    /// The connection's name after the picture on the bar.
    label: bool,
    /// In the settings, a made-up network where NetworkManager has none,
    /// so that the widget has a look to show.
    stand_in: bool,
    /// Whether the panel asked the Wi-Fi cards to look for networks since
    /// it opened, which it does once each time.
    rescanned: Cell<bool>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Hit {
    Device(usize),
    Radio,
    Join(usize),
}

/// Where the panel's tiles and rows are down, at the shipped size.
struct Layout {
    connections: (f32, f32),
    wifi: Option<(f32, f32)>,
    rows: Vec<(Hit, f32, f32)>,
    bottom: f32,
}

/// Wi-Fi's arcs for a signal from 0 to 100.
fn arcs(signal: u8) -> u8 {
    match signal {
        67.. => 3,
        40.. => 2,
        15.. => 1,
        _ => 0,
    }
}

/// How long a line of `text` is at `size`, guessed without the font, as
/// the bar is laid out without one.
fn text_w(text: &str, size: f32) -> f32 {
    text.chars().count() as f32 * size * 0.56
}

impl Network {
    pub fn new(settings: &config::NetworkSettings, size: f32, fit: Fit) -> Self {
        Self {
            size,
            k: fit.scale(size * super::LINE),
            orientation: fit.orientation,
            label: settings.label && fit.orientation == Orientation::Horizontal,
            stand_in: false,
            rescanned: Cell::new(false),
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
        super::sound::pictures::square(Picture::Wifi(3), self.high())
    }

    fn g(&self, v: f32) -> f32 {
        grown(self.size, v)
    }

    fn net(&self) -> Option<Net> {
        match nm::net() {
            Some(Ok(n)) => Some(n),
            _ => self.stand_in.then(nm::sample),
        }
    }

    /// The name the bar shows after the picture: the connection's, or the
    /// network's where it is wireless.
    fn name(n: &Net) -> String {
        match n.primary() {
            Some(d) if d.kind == Kind::Wifi => (n.networks.iter())
                .find(|w| w.in_use)
                .map_or_else(|| d.connection.clone(), |w| w.ssid.clone()),
            Some(d) => d.connection.clone(),
            None => "Offline".into(),
        }
    }

    fn picture(n: &Net) -> Picture {
        match n.primary() {
            Some(d) if d.kind == Kind::Wired => Picture::Wired,
            Some(_) => Picture::Wifi(n.signal().map_or(3, arcs)),
            None => Picture::Offline,
        }
    }

    fn layout(&self, n: &Net) -> Layout {
        let mut rows = Vec::new();
        let top = HEADER;
        let mut y = top + TITLE;
        for i in 0..n.devices.len() {
            rows.push((Hit::Device(i), y, ROW));
            y += ROW;
        }
        if n.devices.is_empty() {
            y += ROW;
        }
        y += TILE_FOOT;
        let connections = (top, y);
        let wifi = n.has_wifi().then(|| {
            let top = y + SPACE;
            rows.push((Hit::Radio, top, TITLE));
            y = top + TITLE;
            for i in 0..n.networks.len() {
                rows.push((Hit::Join(i), y, ROW));
                y += ROW;
            }
            if n.networks.is_empty() {
                y += ROW;
            }
            y += TILE_FOOT;
            (top, y)
        });
        Layout {
            connections,
            wifi,
            rows,
            bottom: y,
        }
    }

    fn hit(&self, n: &Net, at: Point, p0: Point) -> Option<Hit> {
        let (x, y) = ((at.x - p0.x) / self.g(1.0), (at.y - p0.y) / self.g(1.0));
        if !(sheet::INSET..=WIDTH - sheet::INSET).contains(&x) {
            return None;
        }
        (self.layout(n).rows.into_iter())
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
        let net = nm::net();
        let mut s = Sheet::new(scene, pen, p0, self.size, fade).wide(WIDTH);
        let accent = s.pen.theme.primary;
        let (left, right) = (s.left(), s.right());
        let size = self.size;
        let g = |v| grown(size, v);
        let n = match (net, self.stand_in) {
            (Some(Ok(n)), _) => n,
            (_, true) => nm::sample(),
            (other, false) => {
                let why = match other {
                    Some(Err(e)) if e.starts_with("cannot run nmcli") => "nmcli is missing",
                    Some(Err(_)) => "No NetworkManager",
                    _ => "Looking for NetworkManager…",
                };
                heading(
                    &mut s,
                    p0,
                    g,
                    (left, right),
                    Picture::Offline,
                    ("Network", why),
                );
                return;
            }
        };
        let subtitle = match n.primary() {
            Some(d) => format!("{} · {}", Self::name(&n), d.name),
            None => "Offline".into(),
        };
        heading(
            &mut s,
            p0,
            g,
            (left, right),
            Self::picture(&n),
            ("Network", &subtitle),
        );
        let lit = pointer.and_then(|at| self.hit(&n, at, p0));
        let l = self.layout(&n);
        let (top, bottom) = l.connections;
        s.tile(left, right, top, bottom);
        let up = (n.devices.iter())
            .filter(|d| d.state == State::Connected)
            .count();
        let note = format!("{up} up");
        s.tile_title(left, right, top, "Connections", &note);
        if n.devices.is_empty() {
            lines::draw_empty(&mut s, top + TITLE, "No wired, wireless or VPN device");
        }
        if let Some((top, bottom)) = l.wifi {
            s.tile(left, right, top, bottom);
            s.tile_title(left, right, top, "Wi-Fi", "");
            lines::draw_switch(&mut s, top, n.radio, lit == Some(Hit::Radio));
            if n.networks.is_empty() {
                let text = if n.radio {
                    "No networks in reach"
                } else {
                    "The radio is off"
                };
                lines::draw_empty(&mut s, top + TITLE, text);
            }
        }
        for &(hit, top, h) in &l.rows {
            match hit {
                Hit::Device(i) => {
                    let d = &n.devices[i];
                    let picture = match d.kind {
                        Kind::Wired => Picture::Wired,
                        Kind::Wifi if d.state == State::Unavailable => Picture::Offline,
                        Kind::Wifi => Picture::Wifi(n.signal().map_or(3, arcs)),
                        Kind::Vpn => Picture::Shield,
                    };
                    let on = d.state == State::Connected;
                    let name = if d.connection.is_empty() {
                        d.name.clone()
                    } else {
                        d.connection.clone()
                    };
                    let failed = nm::failed(&d.name);
                    let detail = match (d.state, d.address.is_empty()) {
                        (State::Connected, false) => format!("{} · {}", d.name, d.address),
                        (State::Connected, true) => d.name.clone(),
                        (State::Connecting, _) => format!("{} · connecting", d.name),
                        (State::Disconnected, _) => format!("{} · disconnected", d.name),
                        (State::Unavailable, _) => format!("{} · unavailable", d.name),
                    };
                    let detail = failed.unwrap_or(detail);
                    let figure = match (d.state, d.speed) {
                        (State::Connected, Some(s)) if s >= 1000 => format!("{} Gb/s", s / 1000),
                        (State::Connected, Some(s)) => format!("{s} Mb/s"),
                        // A VPN carrying the traffic, as the bar's shield says.
                        (State::Connected, None) if d.name == n.route => "in use".into(),
                        (State::Connected, None) => "up".into(),
                        _ => "down".into(),
                    };
                    let line = Line {
                        picture,
                        on,
                        name: &name,
                        detail: &detail,
                        figure: &figure,
                    };
                    lines::draw(&mut s, top, h, &line, accent, lit == Some(hit));
                }
                Hit::Join(i) => {
                    let w = &n.networks[i];
                    let detail = match (w.in_use, w.secured) {
                        (true, _) => "connected",
                        (false, true) => "secured",
                        (false, false) => "open",
                    };
                    let figure = format!("{}%", w.signal);
                    let line = Line {
                        picture: Picture::Wifi(arcs(w.signal)),
                        on: w.in_use,
                        name: &w.ssid,
                        detail,
                        figure: &figure,
                    };
                    lines::draw(&mut s, top, h, &line, accent, lit == Some(hit));
                }
                Hit::Radio => {}
            }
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

impl Widget for Network {
    fn name(&self) -> &'static str {
        NAME
    }

    /// None without NetworkManager, as the tray takes none without apps.
    fn length(&self) -> f32 {
        let Some(n) = self.net() else {
            return 0.0;
        };
        let text = (self.label).then(|| GAP + text_w(&Self::name(&n), self.size));
        (self.slot() + 2.0 * ROOM + text.unwrap_or(0.0)) * self.k
    }

    fn draw(&self, scene: &mut Scene, center: Point, pen: &mut Pen) {
        let Some(n) = self.net() else {
            return;
        };
        let k = self.k;
        let slot = self.slot() * k;
        let x0 = center.x - self.length() / 2.0 + ROOM * k;
        let c = if self.label {
            Point::new(x0 + slot / 2.0, center.y)
        } else {
            center
        };
        let theme = pen.theme;
        let up = n.primary().is_some();
        let ink = theme.on_surface.alpha(if up { 0.9 } else { 0.45 });
        let picture = Self::picture(&n);
        let side = super::sound::pictures::square(picture, self.high()) * k;
        let px = (side * pen.scale).round() as usize;
        let pixmap = super::sound::pictures::pixmap(picture, px, ink);
        let at = Point::new(c.x - side / 2.0, c.y - side / 2.0);
        scene.push(renderer::Bitmap::new(pixmap, at, pen.scale, 1.0));
        // A VPN up: a shield on the picture's corner, on a disc of the
        // bar's colour that keeps it apart from the picture.
        if n.vpn().is_some() {
            let high = self.high() * k;
            let badge = Point::new(c.x + high * 0.42, c.y - high * 0.34);
            scene.push(Circle {
                center: badge,
                r: high * 0.3,
                color: theme.surface,
            });
            let s = high * 0.5;
            let px = (s * pen.scale).round() as usize;
            let pixmap = super::sound::pictures::pixmap(Picture::Shield, px, theme.primary);
            let at = Point::new(badge.x - s / 2.0, badge.y - s / 2.0);
            scene.push(renderer::Bitmap::new(pixmap, at, pen.scale, 1.0));
        }
        if self.label {
            let size = self.size * k;
            let at = Point::new(x0 + slot + GAP * k, center.y - pen.capitals(0.0, size));
            let ink = theme.on_surface.alpha(if up { 0.9 } else { 0.5 });
            pen.write(scene, &Self::name(&n), at, Align::Start, size, ink);
        }
    }

    fn show(&self, _now: &Zoned) -> String {
        match self.net() {
            Some(n) => match n.primary() {
                Some(d) => format!("{} on {}, {}", Self::name(&n), d.name, d.address),
                None => "offline".into(),
            },
            None => "no NetworkManager".into(),
        }
    }

    fn panel_size(&self) -> (f32, f32) {
        let h = self.net().map_or(HEADER, |n| self.layout(&n).bottom + FOOT);
        (self.g(WIDTH), self.g(h))
    }

    fn hover(&self, _now: &Zoned) -> Option<super::Hover> {
        use super::hover::{Mark, Tone};
        let n = self.net()?;
        let mut h = super::Hover::titled(Self::name(&n));
        if let Some(d) = n.primary() {
            if !d.address.is_empty() {
                h = h.item(Mark::Dot, Tone::Accent, d.address.clone());
            }
            if let Some(s) = n.signal().filter(|_| d.kind == Kind::Wifi) {
                h = h.meter(
                    Mark::Dot,
                    Tone::Accent,
                    f32::from(s) / 100.0,
                    format!("{s}%"),
                );
            }
        }
        if let Some(v) = n.vpn() {
            h = h.item(Mark::Dot, Tone::Second, format!("Through {}", v.connection));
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
        // The networks in reach, looked for once each time it opens.
        if !self.rescanned.replace(true) && !self.stand_in {
            nm::rescan();
        }
        self.draw_card(scene, p0, fade, pointer, pen);
    }

    fn press_panel(&self, at: Point, [p0, _]: [Point; 2]) -> Pressed {
        let Some(Ok(n)) = nm::net() else {
            return Pressed::Nothing;
        };
        match self.hit(&n, at, p0) {
            Some(Hit::Device(i)) => nm::toggle(&n.devices[i]),
            Some(Hit::Radio) => nm::radio(!n.radio),
            Some(Hit::Join(i)) => nm::join(&n.networks[i].ssid),
            None => return Pressed::Nothing,
        }
        Pressed::Redraw
    }

    fn pressable(&self, at: Point, [p0, _]: [Point; 2]) -> bool {
        self.net().is_some_and(|n| self.hit(&n, at, p0).is_some())
    }

    fn follows_pointer(&self) -> bool {
        true
    }

    fn panel_closed(&self) {
        self.rescanned.set(false);
    }

    fn next_change(&self, _now: &Zoned) -> Option<Duration> {
        None
    }
}
