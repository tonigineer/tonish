//! The network on the bar: the connection's picture, the wire, the Wi-Fi
//! sonar or offline, with a shield on its bottom right corner while a VPN
//! or Tailscale's exit node carries the traffic, and Tailscale's mark on
//! its top right while Tailscale is up; then, on a bar along the top or the
//! bottom, the Wi-Fi signal in dBm and the connection's name, as their
//! settings say. The country of Proton's server shows in the hover and on
//! the panel.

use std::f32::consts::{FRAC_PI_2, PI};
use std::time::Instant;

use renderer::shapes::{Arc, Sweep};
use renderer::{Circle, Point, Rgba, Scene};

use super::nm::Net;
use super::tailscale::Tailnet;
use super::vpn::State;
use super::{Network, text_w};
use crate::icons::symbols::Symbol;
use crate::widgets::icon_badge::{self, Corner, Inside};
use crate::widgets::{Align, Pen, toward_light};

/// Along the bar at the shipped size: between the picture and what follows
/// it, and between those, and the room at either end.
const GAP: f32 = 5.0;
const ROOM: f32 = 6.0;
/// The sonar on the 24 units of an icon's box, as tonish's own Wi-Fi symbol
/// has it, so that it stands as large as the icons beside it: the dot's
/// middle and radius, and the arcs' radii about it.
const DOT: (f32, f32) = (12.0, 19.25);
const DOT_R: f32 = 1.35;
const RADII: [f32; 3] = [4.5, 8.5, 12.5];
/// How opaque an arc the signal doesn't reach is, of the picture's colour.
pub(super) const UNLIT: f32 = 0.25;
/// The sonar's wave: the seconds its front takes from the dot until it has
/// passed the last arc, how many units either side of its front it lights
/// an arc, and how far toward the text's colour it takes a lit arc and an
/// unlit one at its height.
pub(super) const WAVE: f32 = 0.6;
const WAVE_CREST: f32 = 3.0;
const WAVE_LIT: f32 = 0.5;
const WAVE_UNLIT: f32 = 0.6;

/// What the bar shows after the picture, each only where it shows.
struct After {
    figure: Option<String>,
    name: Option<String>,
}

impl After {
    fn any(&self) -> bool {
        self.figure.is_some() || self.name.is_some()
    }
}

impl Network {
    fn after(&self, n: &Net) -> After {
        After {
            figure: self.figure(n),
            name: self.label.then(|| Self::name(n)),
        }
    }

    /// None without NetworkManager, as the tray takes none without apps.
    pub(super) fn bar_length(&self) -> f32 {
        let Some(n) = self.net() else {
            return 0.0;
        };
        let after = self.after(&n);
        let text = |t: &Option<String>| t.as_ref().map_or(0.0, |t| GAP + text_w(t, self.size));
        let along = text(&after.figure) + text(&after.name);
        (self.side + 2.0 * ROOM + along) * self.k
    }

    pub(super) fn draw_bar(&self, scene: &mut Scene, center: Point, pen: &mut Pen) {
        let Some(n) = self.net() else {
            return;
        };
        let v = super::vpn::vpns();
        let after = self.after(&n);
        let k = self.k;
        let slot = self.side * k;
        let x0 = center.x - self.bar_length() / 2.0 + ROOM * k;
        let c = if after.any() {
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
        let tailnet = v.as_ref().and_then(|v| v.tailscale.as_ref());
        if tailnet.is_some_and(|t| t.state == State::Up) {
            let at = icon_badge::corner(c, slot, Corner::TopRight);
            let color = icon_badge::color(pen, icon_badge::Kind::Tailnet);
            icon_badge::draw(scene, pen, at, slot, Inside::Symbol(Symbol::Tailnet), color);
        }
        // Over Tailscale's, whose disc its ring meets: the traffic's way out
        // is the one that matters more.
        if n.vpn().is_some() || tailnet.and_then(Tailnet::exit_node).is_some() {
            let at = icon_badge::corner(c, slot, Corner::BottomRight);
            let color = icon_badge::color(pen, icon_badge::Kind::Vpn);
            icon_badge::draw(scene, pen, at, slot, Inside::Symbol(Symbol::Shield), color);
        }
        let size = self.size * k;
        let mut x = x0 + slot;
        if let Some(figure) = &after.figure {
            x += GAP * k;
            let at = Point::new(x, center.y - pen.capitals(0.0, size));
            let ink = theme.on_surface.alpha(0.55);
            pen.write(scene, figure, at, Align::Start, size, ink);
            x += pen.width(figure, size);
        }
        if let Some(name) = &after.name {
            let at = Point::new(x + GAP * k, center.y - pen.capitals(0.0, size));
            let ink = theme.on_surface.alpha(if up { 0.9 } else { 0.5 });
            pen.write(scene, name, at, Align::Start, size, ink);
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
}

#[cfg(test)]
mod tests {
    use renderer::Scene;

    use super::super::nm::tests::{on_wifi, read};
    use super::super::nm::{self, State as Link};
    use super::super::tests::{network, network_with};
    use super::super::vpn::{self, Vpns};
    use super::*;
    use crate::config::{Config, NetworkSettings};
    use crate::icons::symbols::{self, Drawn};
    use crate::panel::Orientation;
    use crate::testing::{until, with_pen};
    use crate::widgets::Widget;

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
        n.devices[0].state = Link::Disconnected;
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

    /// The sample's VPNs without Tailscale, so that Proton alone is up.
    fn proton_up() -> Vpns {
        Vpns {
            tailscale: None,
            ..vpn::sample()
        }
    }

    /// The sample's wire, with the traffic going out of Proton's
    /// connection, as NetworkManager tells it while Proton carries it.
    fn through_proton() -> Net {
        let mut n = nm::sample();
        let mut proton = n.devices[2].clone();
        proton.name = "proton0".into();
        n.devices.push(proton);
        n.route = "proton0".into();
        n
    }

    /// Tailscale up, and Proton not.
    fn tailscale_up() -> Vpns {
        let mut v = vpn::sample();
        v.profiles.clear();
        v
    }

    /// The picture, the first icon `w` draws, and the icon of `symbol` on
    /// it, if one is drawn.
    fn badge(w: &Network, symbol: Symbol) -> (Scene, Drawn, Option<Drawn>) {
        let (scene, icons) = on_bar(w);
        let on = icons.iter().find(|d| d.symbol == symbol).copied();
        (scene, icons[0], on)
    }

    fn color(kind: icon_badge::Kind) -> Rgba {
        with_pen(|pen| icon_badge::color(pen, kind))
    }

    #[test]
    fn the_vpn_s_badge_sits_on_the_bottom_right() {
        let w = network();
        read(nm::sample());
        vpn::tests::read(proton_up());
        assert_eq!(badge(&w, Symbol::Shield).2, None, "out of the wire");
        let surface = with_pen(|pen| pen.theme.surface);
        let mut exit = tailscale_up();
        (exit.tailscale.as_mut().unwrap()).machines[0].exit = true;
        for (n, v, why) in [
            (through_proton(), proton_up(), "Proton"),
            (nm::sample(), exit, "Tailscale's exit node"),
        ] {
            read(n);
            vpn::tests::read(v);
            let (scene, picture, shield) = badge(&w, Symbol::Shield);
            let shield = shield.expect(why);
            let at = icon_badge::corner(picture.center, picture.side, Corner::BottomRight);
            assert_eq!(shield.center, at, "{why}");
            assert_eq!(shield.color, surface, "{why}: cut out of its disc");
            let vpn = color(icon_badge::Kind::Vpn);
            assert!(scene.shapes.iter().any(|s| s.color() == vpn), "{why}");
        }
    }

    #[test]
    fn tailscale_s_badge_sits_on_the_top_right() {
        read(nm::sample());
        let tailnet = color(icon_badge::Kind::Tailnet);
        let up = tailscale_up();
        let mut down = up.clone();
        (down.tailscale.as_mut().unwrap()).state = State::Down;
        let side_bar = network_with(&Config::default().network, Orientation::Vertical);
        for w in [network(), side_bar] {
            vpn::tests::read(up.clone());
            let (scene, picture, mark) = badge(&w, Symbol::Tailnet);
            let mark = mark.expect("up");
            let at = icon_badge::corner(picture.center, picture.side, Corner::TopRight);
            assert_eq!(mark.center, at);
            assert!(scene.shapes.iter().any(|s| s.color() == tailnet));
            assert_eq!(badge(&w, Symbol::Shield).2, None, "no exit node");
            vpn::tests::read(down.clone());
            let (scene, _, mark) = badge(&w, Symbol::Tailnet);
            assert_eq!(mark, None, "down");
            assert!(!scene.shapes.iter().any(|s| s.color() == tailnet));
        }
    }

    /// The country is on the hover and the panel, and the bar draws nothing
    /// past the shield's ring while Proton carries the traffic.
    #[test]
    fn the_bar_writes_no_country() {
        read(through_proton());
        vpn::tests::read(proton_up());
        let w = network();
        let (scene, picture, shield) = badge(&w, Symbol::Shield);
        assert!(shield.is_some());
        let reach = with_pen(|pen| icon_badge::overhang(&pen.icons, picture.side));
        let ring = picture.center.x + picture.side / 2.0 + reach;
        let end = (scene.shapes.iter())
            .map(|s| s.bounds()[1].x)
            .fold(f32::MIN, f32::max);
        assert!(end <= ring, "{end} past {ring}");
    }

    #[test]
    fn the_badges_take_no_room_after_the_picture() {
        let shown = NetworkSettings {
            signal: true,
            ..Config::default().network
        };
        let mut wifi = on_wifi(82);
        wifi.dbm = Some(-56);
        read(wifi.clone());
        let none = Vpns {
            tailscale: None,
            profiles: Vec::new(),
            ..vpn::sample()
        };
        let mut both = vpn::sample();
        (both.tailscale.as_mut().unwrap()).machines[0].exit = true;
        let figure = |scene: &Scene| scene.shapes.last().map(|s| s.bounds());
        for w in [network(), network_with(&shown, Orientation::Horizontal)] {
            vpn::tests::read(none.clone());
            let (plain, _) = on_bar(&w);
            let length = w.length();
            vpn::tests::read(both.clone());
            let (badged, icons) = on_bar(&w);
            let symbols: Vec<Symbol> = icons.iter().map(|d| d.symbol).collect();
            assert!(symbols.ends_with(&[Symbol::Tailnet, Symbol::Shield]));
            assert_eq!(w.length(), length);
            if w.figure(&wifi).is_some() {
                assert_eq!(figure(&badged), figure(&plain), "the dBm");
            }
        }
    }
}
