//! The network: on the bar, the connection in use, wired or wireless with
//! its signal, or none, with a badge of a shield while a VPN is up and one
//! of Tailscale's mark while Tailscale is up; on its panel, the route the
//! internet's traffic takes, the connection's signal and the traffic's
//! ping, and three tiles, the connection, the VPN and Tailscale, each of
//! which opens its page under them: the wired and wireless devices and the
//! networks in reach; the VPNs NetworkManager keeps and Proton's
//! countries; and the tailnet with its machines.
//!
//! Two readers follow it, each with its own `nmcli monitor`: the network's
//! in `nm.rs` and the VPN's in `vpn/link.rs`, which reads Tailscale too.
//! One reader for both would save a monitor, but would rewrite both for no
//! change anyone sees.

mod bar;
mod connection;
mod nm;
mod panel;
mod tailscale;
mod vpn;

use std::cell::Cell;
use std::time::{Duration, Instant};

use jiff::Zoned;
use renderer::{Point, Scene};

use super::icon_badge;
use super::sheet::{self, Sheet, Turning};
use super::{Fit, Pen, Pressed, Widget, grown};
use crate::clipboard::To;
use crate::config;
use crate::fonts::Family;
use crate::icons::symbols::{Symbol, Symbols};
use crate::panel::Orientation;
use crate::units;
use nm::{Kind, Net};
use panel::{Hit, Page, Seen, WIDTH};
use vpn::State;

pub const NAME: &str = "network";

#[derive(Clone, Debug, PartialEq)]
pub struct Network {
    size: f32,
    k: f32,
    /// The icons' box, which its picture on the bar fills.
    side: f32,
    /// Along the bar, before the zoom, how far a stack of one badge and of
    /// two reaches past the picture, before it and after it.
    reach: [(f32, f32); 2],
    orientation: Orientation,
    /// The connection's name after the picture on the bar.
    label: bool,
    /// The Wi-Fi signal in dBm after the picture on the bar, before the
    /// name.
    signal: bool,
    turned: Turning<Page>,
    /// The arcs the sonar lit at its last draw on the bar, `Some(None)` for
    /// a draw off Wi-Fi, and `None` before the first. A widget made again
    /// for new settings starts at `None`, and so sends no wave for a change
    /// it never drew.
    lit: Cell<Option<Option<u8>>>,
    /// When the sonar's last wave set out from its dot.
    wave: Cell<Option<Instant>>,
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

/// Follows the network, the VPNs and Tailscale as `settings` say, the
/// settings of a bar that holds the widget or of the monitor a card shows
/// its panel on, while either does.
pub(crate) fn follow(settings: Option<&config::NetworkSettings>) {
    nm::follow(settings);
    vpn::follow(settings.is_some());
}

/// Whether what either reader read changed since this was last asked.
pub(crate) fn changed() -> bool {
    // Both asked, so that neither change waits for the next nudge.
    let net = nm::changed();
    let vpns = vpn::changed();
    net || vpns
}

/// Keys typed while the panel is open, which go to the field of the page
/// open: the Wi-Fi password on the connection's, the search on the VPN's.
pub(crate) fn key(key: engine::Key) -> bool {
    match panel::page() {
        Page::Connection => connection::key(key),
        Page::Vpn => vpn::key(key),
        Page::Tailscale => false,
    }
}

/// `text` pasted into field `to`, while the panel is open, where the page
/// open still has it.
pub(crate) fn paste(to: To, text: &str) {
    match (to, panel::page()) {
        (To::Password, Page::Connection) => connection::paste(text),
        (To::Vpn, Page::Vpn) => vpn::paste(text),
        _ => {}
    }
}

impl Network {
    pub fn new(settings: &config::NetworkSettings, symbols: &Symbols, size: f32, fit: Fit) -> Self {
        Self {
            size,
            k: fit.scale(symbols.side.max(size * super::LINE)),
            side: symbols.side,
            reach: std::array::from_fn(|i| {
                icon_badge::reach(symbols, symbols.side, fit.orientation, i + 1)
            }),
            orientation: fit.orientation,
            label: settings.label && fit.orientation == Orientation::Horizontal,
            signal: settings.signal && fit.orientation == Orientation::Horizontal,
            turned: Turning::new(),
            lit: Cell::new(None),
            wave: Cell::new(None),
        }
    }

    pub(crate) fn across(&self) -> f32 {
        self.side.max(self.size * super::LINE) * self.k
    }

    fn g(&self, v: f32) -> f32 {
        grown(self.size, v)
    }

    /// The network, where it was read.
    fn net(&self) -> Option<Net> {
        nm::net()?.ok()
    }

    fn seen(&self) -> Option<Seen> {
        Some(Seen {
            net: self.net()?,
            vpns: vpn::vpns(),
        })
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

    /// What the bar shows of `n`, and the panel's heading and the
    /// connection's tile.
    fn symbol(n: &Net) -> Symbol {
        match n.primary() {
            Some(d) if d.kind == Kind::Wired => Symbol::Wired,
            Some(_) => Symbol::Wifi(n.signal().map_or(3, arcs)),
            None => Symbol::Offline,
        }
    }

    /// `at` on the card whose top left corner is `p0`, at the shipped size.
    fn local(&self, at: Point, p0: Point) -> (f32, f32) {
        ((at.x - p0.x) / self.g(1.0), (at.y - p0.y) / self.g(1.0))
    }
}

impl Widget for Network {
    fn name(&self) -> &'static str {
        NAME
    }

    fn length(&self) -> f32 {
        self.bar_length()
    }

    fn draw(&self, scene: &mut Scene, center: Point, pen: &mut Pen) {
        self.draw_bar(scene, center, pen);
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

    /// Where the other panels with two figures have it, grown as the panel
    /// is.
    fn panel_button(&self) -> (f32, f32) {
        let (x, y) = sheet::PAIR_BUTTON;
        (self.g(x), self.g(y))
    }

    /// As high whichever page is open, so that a turn never resizes it.
    fn panel_size(&self) -> (f32, f32) {
        let h = self.net().map_or(sheet::BAND_ALONE, |_| panel::HEIGHT);
        (self.g(WIDTH), self.g(h))
    }

    /// The connection by its name, which the bar shows only with `label`,
    /// then the VPN, Tailscale, the signal and the address, as many as the
    /// hover has room for.
    fn facts(&self, _now: &Zoned) -> Option<super::Facts> {
        use super::hover::{Mark, Tone};
        let n = self.net()?;
        let mark = Mark::Symbol(Self::symbol(&n));
        let mut h = match n.primary() {
            Some(d) => {
                let kind = if d.kind == Kind::Wifi {
                    "Wi-Fi"
                } else {
                    "Wired"
                };
                super::Facts::lead(mark, Tone::Accent, kind, Self::name(&n))
            }
            None => super::Facts::lead(mark, Tone::Faint, "Network", Self::name(&n)),
        };
        if let Some(v) = vpn::vpns() {
            let (tone, place) = match v.active() {
                Some(p) => {
                    let name = p.proton().unwrap_or(&p.name);
                    let place = vpn::place(&v, name).map_or_else(|| name.to_owned(), |(p, _)| p);
                    (Tone::Second, place)
                }
                None => (Tone::Faint, "off".into()),
            };
            h = h.fact(Mark::Symbol(vpn::symbol(&v)), tone, "VPN", place);
            if let Some(t) = &v.tailscale {
                let (tone, on) = match t.state {
                    State::Up => {
                        let on = format!("{} of {} on", t.online(), t.machines.len());
                        (Tone::Second, on)
                    }
                    _ => (Tone::Faint, "off".into()),
                };
                h = h.fact(Mark::Symbol(Symbol::Tailnet), tone, "Tailscale", on);
            }
        }
        if let Some(d) = n.primary() {
            if let Some(s) = n.signal().filter(|_| d.kind == Kind::Wifi) {
                h = h.fact(Mark::Dot, Tone::Accent, "Signal", format!("{s}%"));
            }
            if !d.address.is_empty() {
                h = h.fact(Mark::Dot, Tone::Faint, "Address", d.address.clone());
            }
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
        let mut s = Sheet::new(scene, pen, p0, self.size, fade).wide(WIDTH);
        let Some(seen) = self.seen() else {
            let why = match nm::net() {
                Some(Err(e)) if e.starts_with("cannot run nmcli") => "nmcli is missing",
                Some(Err(_)) => "No NetworkManager",
                _ => "Looking for NetworkManager…",
            };
            let big = s.g(sheet::PAIR_BIG);
            let title = (Symbol::Offline, "Network", Some(why));
            s.band(title, &[], Family::Sans.into(), big);
            return;
        };
        let lit = pointer.and_then(|at| {
            let (x, y) = self.local(at, p0);
            self.hit(&seen, x, y)
        });
        self.draw_card(&mut s, &seen, lit);
    }

    fn press_panel(&self, at: Point, [p0, _]: [Point; 2], button: engine::Button) -> Pressed {
        if button != engine::Button::Left {
            return Pressed::Nothing;
        }
        let Some(Ok(net)) = nm::net() else {
            return Pressed::Nothing;
        };
        let seen = Seen {
            net,
            vpns: vpn::vpns(),
        };
        let (x, y) = self.local(at, p0);
        let v = seen.vpns.as_ref();
        match self.hit(&seen, x, y) {
            Some(Hit::Tile(page)) => self.turn(page),
            Some(Hit::Connection(hit)) => connection::press(&seen.net, hit),
            Some(Hit::Vpn(hit)) => v.into_iter().for_each(|v| vpn::press(v, hit)),
            Some(Hit::Tailscale(hit)) => v.into_iter().for_each(|v| tailscale::press(v, hit)),
            None => return Pressed::Nothing,
        }
        Pressed::Redraw
    }

    fn pressable(&self, at: Point, [p0, _]: [Point; 2]) -> bool {
        let (x, y) = self.local(at, p0);
        self.seen().is_some_and(|s| self.hit(&s, x, y).is_some())
    }

    fn follows_pointer(&self) -> bool {
        true
    }

    /// The list on the page open: the networks, the countries or the
    /// machines.
    fn scroll_panel(&self, _at: Point, _rect: [Point; 2], steps: f32) -> bool {
        let Some(seen) = self.seen() else {
            return false;
        };
        let v = seen.vpns.as_ref();
        match panel::page() {
            Page::Connection => connection::scroll(&seen.net, steps),
            Page::Vpn => v.is_some_and(|v| vpn::scroll(v, steps)),
            Page::Tailscale => v.is_some_and(|v| tailscale::scroll(v, steps)),
        }
    }

    /// The networks in reach, and a file downloaded since, or a change
    /// NetworkManager has not told of, are looked for once each time it
    /// opens.
    fn panel_opened(&self) {
        if let Some(n) = self.net() {
            nm::rescan(&n);
        }
        vpn::opened();
    }

    /// The page stays for the next time it opens; what was typed and
    /// scrolled on each goes.
    fn panel_closed(&self) {
        self.turned.end();
        connection::closed();
        vpn::closed();
        tailscale::closed();
    }

    /// A frame at a time while a page slides in.
    fn next_change(&self, _now: &Zoned) -> Option<Duration> {
        self.turned.turns().then_some(Duration::from_millis(12))
    }

    /// While the sonar's wave runs.
    fn moving(&self) -> bool {
        (self.wave.get()).is_some_and(|at| at.elapsed().as_secs_f32() < bar::WAVE)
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

    use super::nm::tests::read;
    use super::*;
    use crate::config::{Config, NetworkSettings};

    pub(super) fn network() -> Network {
        network_with(&Config::default().network, Orientation::Horizontal)
    }

    pub(super) fn network_with(settings: &NetworkSettings, orientation: Orientation) -> Network {
        network_in(settings, orientation, |_| {})
    }

    /// As [`network_with`], with the shipped icons as `set` leaves them.
    pub(super) fn network_in(
        settings: &NetworkSettings,
        orientation: Orientation,
        set: impl FnOnce(&mut Symbols),
    ) -> Network {
        let config = Config::default();
        let mut symbols = Symbols::from_config(&config);
        set(&mut symbols);
        let fit = Fit::new(orientation, config.bar.thickness);
        Network::new(settings, &symbols, config.font.size, fit)
    }

    /// The panel of `w`, from the origin.
    pub(super) fn panel(w: &Network) -> [Point; 2] {
        let (width, height) = w.panel_size();
        [Point::new(0.0, 0.0), Point::new(width, height)]
    }

    /// Where on the panel of `w` a press is on `hit`, found as the pointer
    /// would find it, in the middle of a tile across or of a row down, or
    /// `None` where nothing is.
    pub(super) fn spot(w: &Network, hit: Hit) -> Option<Point> {
        let seen = Seen {
            net: nm::net()?.ok()?,
            vpns: vpn::vpns(),
        };
        let downs = (0..panel::HEIGHT as usize).map(|y| y as f32 + 0.5);
        let at = downs
            .flat_map(|y| [WIDTH / 6.0, WIDTH / 2.0, WIDTH * 5.0 / 6.0].map(|x| (x, y)))
            .find(|&(x, y)| w.hit(&seen, x, y) == Some(hit))?;
        Some(Point::new(w.g(at.0), w.g(at.1)))
    }

    /// A press on `hit` of the panel of `w`, which has to show it.
    pub(super) fn press(w: &Network, hit: Hit) -> Pressed {
        let at = spot(w, hit).unwrap_or_else(|| panic!("no {hit:?} on the panel"));
        w.press_panel(at, panel(w), engine::Button::Left)
    }

    /// A Wi-Fi card is asked to look for networks as the panel opens, unless
    /// its radio is off, which NetworkManager refuses, or there is none.
    #[test]
    fn the_panel_opening_asks_wi_fi_to_scan_only_while_its_radio_is_on() {
        let scanned = |net: Net| {
            read(net);
            vpn::tests::read(vpn::sample());
            network().panel_opened();
            scans()
        };
        assert_eq!(scanned(nm::sample()), 1);
        let off = Net {
            radio: false,
            ..nm::sample()
        };
        assert_eq!(scanned(off), 0, "with the radio off");
        let mut wired = nm::sample();
        wired.devices.retain(|d| d.kind != nm::Kind::Wifi);
        assert_eq!(scanned(wired), 0, "without a Wi-Fi card");
    }

    /// The scans the Wi-Fi cards were asked for since this was last asked.
    fn scans() -> usize {
        (nm::tests::acted().iter())
            .filter(|a| a.last().map(String::as_str) == Some("rescan"))
            .count()
    }

    /// However soon it opens again, and not as it is drawn folding shut
    /// after it closed.
    #[test]
    fn the_networks_are_looked_for_at_every_opening() {
        read(nm::sample());
        vpn::tests::read(vpn::sample());
        let w = network();
        let draw = |fade: f32| {
            crate::testing::with_pen(|pen| {
                w.draw_panel(&mut renderer::Scene::new(), panel(&w), fade, None, pen);
            });
        };
        for _ in 0..2 {
            w.panel_opened();
            draw(1.0);
            assert_eq!(scans(), 1);
            w.panel_closed();
            draw(0.5);
            draw(0.0);
            assert_eq!(scans(), 0, "as it folds");
        }
    }

    #[test]
    fn keys_go_to_the_open_page_s_field() {
        read(nm::sample());
        vpn::tests::read(vpn::sample());
        let w = network();
        press(&w, Hit::Tile(Page::Connection));
        press(&w, Hit::Connection(connection::Hit::Join(0)));
        assert!(key(Key::Char('p')));
        press(&w, Hit::Tile(Page::Vpn));
        assert!(key(Key::Char('n')));
        assert_eq!(connection::tests::typed().as_deref(), Some("p"));
        assert_eq!(vpn::tests::typed(), "n");
        press(&w, Hit::Tile(Page::Tailscale));
        assert!(!key(Key::Char('x')), "Tailscale's page has no field");
        assert!(!key(Key::Escape), "and so Escape closes the panel");
        press(&w, Hit::Tile(Page::Connection));
        assert!(key(Key::Char('w')));
        assert_eq!(connection::tests::typed().as_deref(), Some("pw"));
        assert_eq!(vpn::tests::typed(), "n");
    }

    #[test]
    fn escape_clears_what_is_typed_before_it_closes() {
        read(nm::sample());
        vpn::tests::read(vpn::sample());
        let w = network();
        press(&w, Hit::Tile(Page::Vpn));
        assert!(!key(Key::Escape), "nothing typed: the panel closes");
        key(Key::Char('d'));
        assert!(key(Key::Escape));
        assert_eq!(vpn::tests::typed(), "");
        assert!(!key(Key::Escape));
        press(&w, Hit::Tile(Page::Connection));
        press(&w, Hit::Connection(connection::Hit::Join(0)));
        assert!(key(Key::Escape), "the password's field goes first");
        assert_eq!(connection::asked(), None);
        assert!(!key(Key::Escape));
    }

    /// What the clipboard gave for the paste Ctrl+V asked for, handed over
    /// as the shell hands it.
    fn pasted() {
        let (to, text) = crate::clipboard::one_paste();
        paste(to, &text);
    }

    /// As though it were typed, so that Enter joins the country found; and
    /// dropped where the search's page is no longer open when it comes.
    #[test]
    fn ctrl_v_pastes_into_the_country_filter() {
        read(nm::sample());
        vpn::tests::read(vpn::sample());
        let w = network();
        press(&w, Hit::Tile(Page::Vpn));
        crate::clipboard::stand_in(" Swi\n");
        assert!(key(Key::Ctrl('v')));
        pasted();
        assert_eq!(vpn::tests::typed(), "Swi");
        assert!(key(Key::Enter));
        assert_eq!(vpn::tests::acted(), ["CH#310"]);
        key(Key::Ctrl('v'));
        press(&w, Hit::Tile(Page::Connection));
        pasted();
        assert_eq!(vpn::tests::typed(), "Swi");
    }

    #[test]
    fn ctrl_v_pastes_into_the_password() {
        read(nm::sample());
        vpn::tests::read(vpn::sample());
        let w = network();
        press(&w, Hit::Tile(Page::Connection));
        press(&w, Hit::Connection(connection::Hit::Join(0)));
        key(Key::Char('p'));
        crate::clipboard::stand_in("ass word\n");
        assert!(key(Key::Ctrl('v')));
        pasted();
        assert_eq!(connection::tests::typed().as_deref(), Some("pass word"));
        // Dropped where the password's page is no longer open when it
        // comes.
        key(Key::Ctrl('v'));
        press(&w, Hit::Tile(Page::Vpn));
        pasted();
        assert_eq!(connection::tests::typed().as_deref(), Some("pass word"));
        assert_eq!(vpn::tests::typed(), "");
    }

    #[test]
    fn the_hover_says_the_vpn_and_tailscale() {
        let now = Zoned::now();
        let facts = |w: &Network| -> Vec<(String, String)> {
            let h = w.facts(&now).unwrap();
            (h.figures().into_iter())
                .map(|(label, value)| (label.to_owned(), value.to_owned()))
                .collect()
        };
        let fact = |label: &str, value: &str| (label.to_owned(), value.to_owned());
        read(nm::sample());
        let w = network();
        let wired = facts(&w);
        assert_eq!(wired[0], fact("Wired", "Wired connection 1"));
        assert!(!wired.iter().any(|(l, _)| l == "VPN"), "before it is read");
        vpn::tests::read(vpn::sample());
        let all = facts(&w);
        assert_eq!(all[0], fact("Wired", "Wired connection 1"));
        assert_eq!(all[1], fact("VPN", "Frankfurt, Germany"));
        assert_eq!(all[2], fact("Tailscale", "3 of 4 on"));
        assert_eq!(all[3], fact("Address", "192.168.178.50"));
        let mut off = vpn::sample();
        off.profiles[0].state = vpn::State::Down;
        (off.tailscale.as_mut().unwrap()).state = vpn::State::Down;
        vpn::tests::read(off.clone());
        let down = facts(&w);
        assert_eq!(down[1], fact("VPN", "off"));
        assert_eq!(down[2], fact("Tailscale", "off"));
        off.tailscale = None;
        vpn::tests::read(off);
        assert!(!facts(&w).iter().any(|(l, _)| l == "Tailscale"));
    }
}
