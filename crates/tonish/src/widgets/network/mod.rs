//! The network: on the bar, the connection in use, wired or wireless with
//! its signal, or none, and a shield while a VPN is up; on its panel, the
//! wired, wireless and VPN connections, which a click brings up or down,
//! and where there is a Wi-Fi card, its radio and the networks in reach,
//! which a click joins, or for a secured one NetworkManager keeps no
//! password for, asks the password of under its row.

mod nm;

use std::cell::Cell;
use std::f32::consts::{FRAC_PI_2, PI};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use jiff::Zoned;
use renderer::shapes::{Arc, Sweep};
use renderer::{Circle, Point, Rgba, Scene};

use super::lines::{self, Line, ROW};
use super::sheet::{self, HEADER, SPACE, Sheet};
use super::{Align, Fit, Pen, Pressed, Widget, grown, toward_light};
use crate::config;
use crate::icons::symbols::{self, Symbol, Symbols};
use crate::panel::Orientation;
use crate::sync::lock;
use crate::units;
use nm::{Kind, Net, State};
pub(crate) use nm::{changed, follow};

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
/// The password's line, as high as the VPN's search.
const FIELD: f32 = 34.0;
/// The sonar on the 24 units of an icon's box, as tonish's own Wi-Fi symbol
/// has it, so that it stands as large as the icons beside it: the dot's
/// middle and radius, and the arcs' radii about it.
const DOT: (f32, f32) = (12.0, 19.25);
const DOT_R: f32 = 1.35;
const RADII: [f32; 3] = [4.5, 8.5, 12.5];
/// How opaque an arc the signal doesn't reach is, of the picture's colour.
const UNLIT: f32 = 0.25;
/// The sonar's wave: the seconds its front takes from the dot until it has
/// passed the last arc, how many units either side of its front it lights
/// an arc, and how far toward the text's colour it takes a lit arc and an
/// unlit one at its height.
const WAVE: f32 = 0.6;
const WAVE_CREST: f32 = 3.0;
const WAVE_LIT: f32 = 0.5;
const WAVE_UNLIT: f32 = 0.6;

/// The network whose password is asked for, and what was typed: the shell
/// hands the keys to [`key`], which has no widget.
static ASKING: Mutex<Option<Asking>> = Mutex::new(None);

struct Asking {
    ssid: String,
    typed: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Network {
    size: f32,
    k: f32,
    /// The icons' box, which its picture on the bar fills.
    side: f32,
    orientation: Orientation,
    /// The connection's name after the picture on the bar.
    label: bool,
    /// The Wi-Fi signal in dBm after the picture on the bar, before the
    /// name.
    signal: bool,
    /// In the settings, a made-up network where NetworkManager has none,
    /// so that the widget has a look to show.
    stand_in: bool,
    /// Whether the panel asked the Wi-Fi cards to look for networks since
    /// it opened, which it does once each time.
    rescanned: Cell<bool>,
    /// The arcs the sonar lit at its last draw on the bar, `Some(None)` for
    /// a draw off Wi-Fi, and `None` before the first. A widget made again
    /// for new settings starts at `None`, and so sends no wave for a change
    /// it never drew.
    lit: Cell<Option<Option<u8>>>,
    /// When the sonar's last wave set out from its dot.
    wave: Cell<Option<Instant>>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Hit {
    Device(usize),
    Radio,
    Join(usize),
    Password,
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

/// The network whose password is asked for, while one is.
fn asked() -> Option<String> {
    lock(&ASKING).as_ref().map(|a| a.ssid.clone())
}

/// Keys typed while the panel asks for a password: Enter joins with it, and
/// Escape leaves the field, before a second closes the panel.
pub(crate) fn key(key: engine::Key) -> bool {
    use engine::Key;
    let mut asking = lock(&ASKING);
    let Some(a) = asking.as_mut() else {
        return false;
    };
    match key {
        Key::Char(c) if !c.is_control() => a.typed.push(c),
        Key::Backspace => {
            a.typed.pop();
        }
        Key::Escape => *asking = None,
        Key::Enter if a.typed.is_empty() => {}
        Key::Enter => {
            let a = asking.take().expect("asked for above");
            if let Some(Ok(n)) = nm::net()
                && let Some(card) = n.wifi()
            {
                nm::join_with(&a.ssid, &card.name, a.typed);
            }
        }
        _ => return false,
    }
    drop(asking);
    nm::tell();
    true
}

impl Network {
    pub fn new(settings: &config::NetworkSettings, symbols: &Symbols, size: f32, fit: Fit) -> Self {
        Self {
            size,
            k: fit.scale(symbols.side.max(size * super::LINE)),
            side: symbols.side,
            orientation: fit.orientation,
            label: settings.label && fit.orientation == Orientation::Horizontal,
            signal: settings.signal && fit.orientation == Orientation::Horizontal,
            stand_in: false,
            rescanned: Cell::new(false),
            lit: Cell::new(None),
            wave: Cell::new(None),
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

    /// The network as read; standing in, the made-up one where none was,
    /// and for a widget no bar holds, whose reader rests.
    fn net(&self) -> Option<Net> {
        match self.read() {
            Some(Ok(n)) => Some(n),
            _ => self.stand_in.then(nm::sample),
        }
    }

    fn read(&self) -> Option<Result<Net, String>> {
        if self.stand_in && !nm::followed() {
            return None;
        }
        nm::net()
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

    /// The signal the bar shows after the picture, where it shows one and
    /// is on Wi-Fi.
    fn figure(&self, n: &Net) -> Option<String> {
        let dbm = n.wifi_in_use().and(n.dbm).filter(|_| self.signal)?;
        Some(units::dbm(dbm))
    }

    /// What the bar shows of `n`, and the panel's heading.
    fn symbol(n: &Net) -> Symbol {
        match n.primary() {
            Some(d) if d.kind == Kind::Wired => Symbol::Wired,
            Some(_) => Symbol::Wifi(n.signal().map_or(3, arcs)),
            None => Symbol::Offline,
        }
    }

    /// The arcs the bar's sonar lights, where Wi-Fi is the connection in
    /// use.
    fn sonar(n: &Net) -> Option<u8> {
        match Self::symbol(n) {
            Symbol::Wifi(arcs) => Some(arcs),
            _ => None,
        }
    }

    /// Sends a wave where the sonar lights `arcs`, and the last draw lit
    /// another number of them, or drew no sonar. Only then: a wave at every
    /// reading would draw frames for nothing new.
    fn send_wave(&self, arcs: Option<u8>) {
        let before = self.lit.replace(Some(arcs));
        if arcs.is_some() && before.is_some_and(|b| b != arcs) {
            self.wave.set(Some(Instant::now()));
        }
    }

    /// The sonar in a box `side` square round `c`, with `arcs` of its arcs
    /// lit in `ink`, and its wave, while one runs, lighting each part as its
    /// front passes. Drawn with shapes rather than as an icon, whatever the
    /// set, for the wave to light one arc at a time.
    fn draw_sonar(&self, scene: &mut Scene, c: Point, side: f32, arcs: u8, ink: Rgba, pen: &Pen) {
        let u = pen.icons.unit(side);
        let pivot = Point::new(c.x + (DOT.0 - 12.0) * u, c.y + (DOT.1 - 12.0) * u);
        let reach = RADII[2] + WAVE_CREST;
        let front = (self.wave.get()).map(|at| at.elapsed().as_secs_f32() / WAVE * reach);
        let crest = |r: f32| front.map_or(0.0, |f| (1.0 - (f - r).abs() / WAVE_CREST).max(0.0));
        let theme = pen.theme;
        scene.push(Circle {
            center: pivot,
            r: DOT_R * u,
            color: toward_light(ink, WAVE_LIT * crest(0.0), theme),
        });
        let line = pen.icons.line(side);
        for (i, r) in RADII.into_iter().enumerate() {
            let color = if i < usize::from(arcs) {
                toward_light(ink, WAVE_LIT * crest(r), theme)
            } else {
                toward_light(ink.faded(UNLIT), WAVE_UNLIT * crest(r), theme)
            };
            let r = r * u;
            let circle = [
                Point::new(pivot.x - r, pivot.y - r),
                Point::new(pivot.x + r, pivot.y + r),
            ];
            // A quarter turn about straight up.
            let sweep = Sweep {
                pivot,
                from: 1.25 * PI,
                turn: FRAC_PI_2,
            };
            scene.push(Arc::new(circle, line, sweep, color));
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
            let asking = asked();
            for (i, w) in n.networks.iter().enumerate() {
                rows.push((Hit::Join(i), y, ROW));
                y += ROW;
                if asking.as_ref() == Some(&w.ssid) {
                    rows.push((Hit::Password, y, FIELD));
                    y += FIELD;
                }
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
        let net = self.read();
        let mut s = Sheet::new(scene, pen, p0, self.size, fade).wide(WIDTH);
        let accent = s.pen.theme.primary;
        let (left, right) = (s.left(), s.right());
        let n = match (net, self.stand_in) {
            (Some(Ok(n)), _) => n,
            (_, true) => nm::sample(),
            (other, false) => {
                let why = match other {
                    Some(Err(e)) if e.starts_with("cannot run nmcli") => "nmcli is missing",
                    Some(Err(_)) => "No NetworkManager",
                    _ => "Looking for NetworkManager…",
                };
                s.header(Symbol::Offline, "Network", why, accent);
                return;
            }
        };
        let subtitle = match n.primary() {
            Some(d) => format!("{} · {}", Self::name(&n), d.name),
            None => "Offline".into(),
        };
        s.header(Self::symbol(&n), "Network", &subtitle, accent);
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
                        Kind::Wired => Symbol::Wired,
                        Kind::Wifi if d.state == State::Unavailable => Symbol::Offline,
                        Kind::Wifi => Symbol::Wifi(n.signal().map_or(3, arcs)),
                        Kind::Vpn => Symbol::Shield,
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
                    let failed = nm::failed(&w.ssid);
                    let figure = format!("{}%", w.signal);
                    let line = Line {
                        picture: Symbol::Wifi(arcs(w.signal)),
                        on: w.in_use,
                        name: &w.ssid,
                        detail: failed.as_deref().unwrap_or(detail),
                        figure: &figure,
                    };
                    lines::draw(&mut s, top, h, &line, accent, lit == Some(hit));
                }
                Hit::Password => {
                    // Dots, never the password, so that no one beside the
                    // screen reads it.
                    let dots = lock(&ASKING)
                        .as_ref()
                        .map_or(0, |a| a.typed.chars().count());
                    let dots = "•".repeat(dots);
                    let hint = "Password, then Enter";
                    s.field(top, h, Symbol::Lock, &dots, hint, lit == Some(hit));
                }
                Hit::Radio => {}
            }
        }
    }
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
        let figure = self.figure(&n).map(|f| GAP + text_w(&f, self.size));
        let text = (self.label).then(|| GAP + text_w(&Self::name(&n), self.size));
        (self.side + 2.0 * ROOM + figure.unwrap_or(0.0) + text.unwrap_or(0.0)) * self.k
    }

    fn draw(&self, scene: &mut Scene, center: Point, pen: &mut Pen) {
        let Some(n) = self.net() else {
            return;
        };
        let k = self.k;
        let slot = self.side * k;
        let x0 = center.x - self.length() / 2.0 + ROOM * k;
        let figure = self.figure(&n);
        let c = if self.label || figure.is_some() {
            Point::new(x0 + slot / 2.0, center.y)
        } else {
            center
        };
        let theme = pen.theme;
        let up = n.primary().is_some();
        let rest = pen.icons.rest(theme);
        let ink = if up { rest } else { rest.faded(0.5) };
        let sonar = Self::sonar(&n);
        self.send_wave(sonar);
        match sonar {
            Some(arcs) => self.draw_sonar(scene, c, slot, arcs, ink, pen),
            None => pen.icon(scene, Self::symbol(&n), c, slot, ink),
        }
        // A VPN up: a shield on the picture's corner, on a disc of the
        // bar's colour that keeps it apart from the picture.
        if n.vpn().is_some() {
            let high = slot * symbols::INK;
            let badge = Point::new(c.x + high * 0.42, c.y - high * 0.34);
            scene.push(Circle {
                center: badge,
                r: high * 0.3,
                color: theme.surface,
            });
            pen.icon(scene, Symbol::Shield, badge, high * 0.5, theme.primary);
        }
        let size = self.size * k;
        let mut x = x0 + slot;
        if let Some(figure) = figure {
            x += GAP * k;
            let at = Point::new(x, center.y - pen.capitals(0.0, size));
            let ink = theme.on_surface.alpha(0.55);
            pen.write(scene, &figure, at, Align::Start, size, ink);
            x += pen.width(&figure, size);
        }
        if self.label {
            let at = Point::new(x + GAP * k, center.y - pen.capitals(0.0, size));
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

    /// The connection by its name, which the bar shows only with `label`,
    /// then its signal, its address and the VPN.
    fn hover(&self, _now: &Zoned) -> Option<super::Hover> {
        use super::hover::{Mark, Tone};
        let n = self.net()?;
        let mark = Mark::Symbol(Self::symbol(&n));
        let Some(d) = n.primary() else {
            return Some(super::Hover::lead(
                mark,
                Tone::Faint,
                "Network",
                Self::name(&n),
            ));
        };
        let kind = if d.kind == Kind::Wifi {
            "Wi-Fi"
        } else {
            "Wired"
        };
        let mut h = super::Hover::lead(mark, Tone::Accent, kind, Self::name(&n));
        if let Some(s) = n.signal().filter(|_| d.kind == Kind::Wifi) {
            h = h.fact(Mark::Dot, Tone::Accent, "Signal", format!("{s}%"));
        }
        if !d.address.is_empty() {
            h = h.fact(Mark::Dot, Tone::Faint, "Address", d.address.clone());
        }
        if let Some(v) = n.vpn() {
            h = h.fact(
                Mark::Symbol(Symbol::Shield),
                Tone::Second,
                "Through",
                v.connection.clone(),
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
            Some(Hit::Join(i)) => {
                let w = &n.networks[i];
                let mut asking = lock(&ASKING);
                let again = asking.as_ref().is_some_and(|a| a.ssid == w.ssid);
                *asking = None;
                if n.asks(w) && !again {
                    *asking = Some(Asking {
                        ssid: w.ssid.clone(),
                        typed: String::new(),
                    });
                } else if !again {
                    nm::join(&w.ssid);
                }
            }
            Some(Hit::Password) => {}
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
        *lock(&ASKING) = None;
    }

    fn next_change(&self, _now: &Zoned) -> Option<Duration> {
        None
    }

    /// While the sonar's wave runs.
    fn moving(&self) -> bool {
        (self.wave.get()).is_some_and(|at| at.elapsed().as_secs_f32() < WAVE)
    }
}

/// Has the widget show Wi-Fi in use at `signal`, from 0 to 100, as
/// NetworkManager's, for the shell's tests.
#[cfg(test)]
pub(crate) fn show_wifi(signal: u8) {
    nm::tests::read(nm::tests::on_wifi(signal));
}

#[cfg(test)]
mod tests {
    use engine::Key;

    use super::nm::tests::{acted, on_wifi, read};
    use super::*;
    use crate::config::{Config, NetworkSettings};
    use crate::icons::symbols::Drawn;
    use crate::testing::{until, with_pen};

    fn network() -> Network {
        network_with(&Config::default().network, Orientation::Horizontal)
    }

    fn network_with(settings: &NetworkSettings, orientation: Orientation) -> Network {
        let config = Config::default();
        let symbols = Symbols::from_config(&config);
        let fit = Fit::new(orientation, config.bar.thickness);
        Network::new(settings, &symbols, config.font.size, fit)
    }

    /// What `w` draws on the bar round (100, 20), and the icons among it.
    fn on_bar(w: &Network) -> (Scene, Vec<Drawn>) {
        symbols::drawn(|| {
            with_pen(|pen| {
                let mut scene = Scene::new();
                w.draw(&mut scene, Point::new(100.0, 20.0), pen);
                scene
            })
        })
    }

    /// The colour a picture on the bar is in at rest.
    fn ink() -> Rgba {
        with_pen(|pen| pen.icons.rest(pen.theme))
    }

    /// The sample with no connection up.
    fn offline() -> Net {
        let mut n = nm::sample();
        n.devices[0].state = State::Disconnected;
        n
    }

    #[test]
    fn on_wi_fi_the_bar_draws_a_sonar_lit_by_the_signal() {
        let ink = ink();
        for (signal, lit) in [(5, 0), (30, 1), (50, 2), (82, 3)] {
            read(on_wifi(signal));
            let (scene, icons) = on_bar(&network());
            assert_eq!(icons, [], "{signal}: no icon of the set");
            let colors: Vec<Rgba> = scene.shapes.iter().map(|s| s.color()).collect();
            let mut want = vec![ink];
            want.extend((0..3).map(|i| if i < lit { ink } else { ink.faded(UNLIT) }));
            assert_eq!(
                colors, want,
                "{signal}: the dot, then the arcs from the inside out"
            );
            let widths: Vec<f32> = (scene.shapes.iter())
                .map(|s| s.bounds()[1].x - s.bounds()[0].x)
                .collect();
            assert!(widths.windows(2).all(|w| w[0] < w[1]), "{widths:?}");
        }
    }

    /// The widget is made again for new settings, and its first draw knows
    /// no arcs from before.
    #[test]
    fn a_change_of_an_arc_sends_a_wave_and_a_reading_without_one_none() {
        let ink = ink();
        let w = network();
        read(on_wifi(82));
        on_bar(&w);
        assert!(!w.moving(), "the first draw");
        read(on_wifi(70));
        on_bar(&w);
        assert!(!w.moving(), "a reading that lights as many arcs");
        read(on_wifi(30));
        let (scene, _) = on_bar(&w);
        assert!(w.moving(), "one arc where there were three");
        let dot = scene.shapes[0].color();
        assert!(dot.a > ink.a, "it sets out from the dot: {dot:?}");
        assert!(until(|| !w.moving()));
        let (scene, _) = on_bar(&w);
        assert_eq!(scene.shapes[3].color(), ink.faded(UNLIT), "it has passed");
        assert!(!w.moving());
    }

    #[test]
    fn connecting_to_wi_fi_sends_a_wave() {
        for (before, name) in [(nm::sample(), "wired"), (offline(), "offline")] {
            let w = network();
            read(before);
            on_bar(&w);
            assert!(!w.moving(), "{name}");
            read(on_wifi(82));
            on_bar(&w);
            assert!(w.moving(), "from {name}");
        }
    }

    #[test]
    fn wired_and_offline_keep_their_symbols() {
        for (n, symbol) in [(nm::sample(), Symbol::Wired), (offline(), Symbol::Offline)] {
            read(n);
            let w = network();
            let (_, icons) = on_bar(&w);
            let symbols: Vec<Symbol> = icons.iter().map(|d| d.symbol).collect();
            assert_eq!(symbols, [symbol]);
            assert!(!w.moving(), "{symbol:?}");
        }
    }

    #[test]
    fn the_signal_shows_after_the_sonar_only_with_its_setting_and_a_figure() {
        let shown = NetworkSettings {
            signal: true,
            ..Config::default().network
        };
        let w = network_with(&shown, Orientation::Horizontal);
        let mut n = on_wifi(82);
        n.dbm = Some(-56);
        read(n.clone());
        assert_eq!(w.figure(&n).as_deref(), Some("-56 dBm"));
        assert!(w.length() > network().length());
        let (scene, _) = on_bar(&w);
        let sonar_end = (scene.shapes[..4].iter())
            .map(|s| s.bounds()[1].x)
            .fold(f32::MIN, f32::max);
        let figure = &scene.shapes[4..];
        assert!(!figure.is_empty(), "the figure is written");
        assert!(figure.iter().all(|s| s.bounds()[0].x > sonar_end));
        let (plain, _) = on_bar(&network());
        assert_eq!(
            plain.shapes.len(),
            4,
            "without the setting, the sonar alone"
        );
        let down = network_with(&shown, Orientation::Vertical);
        assert_eq!(down.figure(&n), None, "on a bar down a side");
        let mut wired = nm::sample();
        wired.dbm = Some(-56);
        n.dbm = None;
        for (n, why) in [(n, "without a figure"), (wired, "on a wire")] {
            read(n.clone());
            assert_eq!(w.figure(&n), None, "{why}");
            let length = network().length();
            assert_eq!(w.length(), length, "{why}");
        }
    }

    /// A press on `hit` of the panel of `w` showing `n`.
    fn press(w: &Network, n: &Net, hit: Hit) -> Pressed {
        let (_, top, h) = (w.layout(n).rows.into_iter())
            .find(|&(row, ..)| row == hit)
            .unwrap();
        let at = Point::new(w.g(WIDTH / 2.0), w.g(top + h / 2.0));
        let panel = [Point::new(0.0, 0.0), Point::new(w.g(WIDTH), w.g(1000.0))];
        w.press_panel(at, panel)
    }

    #[test]
    fn a_secured_network_without_a_connection_asks_for_a_password() {
        // Two secured networks, of which NetworkManager keeps neither.
        let n = nm::sample();
        read(n.clone());
        let w = network();
        assert_eq!(press(&w, &n, Hit::Join(0)), Pressed::Redraw);
        assert_eq!(asked().as_deref(), Some("Home"));
        assert!(
            w.layout(&n)
                .rows
                .iter()
                .any(|&(row, ..)| row == Hit::Password)
        );
        assert!(key(Key::Char('x')) && key(Key::Escape));
        assert_eq!(asked(), None, "Escape leaves the field");
        press(&w, &n, Hit::Join(0));
        press(&w, &n, Hit::Join(0));
        assert_eq!(asked(), None, "and so does a second click");
        press(&w, &n, Hit::Join(0));
        for k in [
            Key::Char('h'),
            Key::Char('x'),
            Key::Backspace,
            Key::Char('i'),
        ] {
            assert!(key(k), "{k:?}");
        }
        assert_eq!(lock(&ASKING).as_ref().unwrap().typed, "hi");
        assert!(acted().is_empty(), "nothing joined until Enter");
        assert!(key(Key::Enter));
        assert_eq!(acted(), [["join", "Home", "wlan0"]]);
        assert_eq!(asked(), None);
        assert!(
            !key(Key::Char('x')),
            "without the field, a key goes elsewhere"
        );
    }

    #[test]
    fn an_open_or_known_network_joins_at_once() {
        let mut n = nm::sample();
        n.networks[0].secured = false;
        n.known.push(n.networks[1].ssid.clone());
        read(n.clone());
        let w = network();
        for (i, ssid) in [(0, "Home"), (1, "Neighbours")] {
            assert_eq!(press(&w, &n, Hit::Join(i)), Pressed::Redraw);
            assert_eq!(asked(), None, "{ssid}");
            assert_eq!(acted(), [["device", "wifi", "connect", ssid]]);
        }
    }
}
