//! The network on the bar: the connection's picture, the wire, the Wi-Fi
//! sonar or offline, with a shield on its corner while a VPN or Tailscale's
//! exit node carries the traffic; then, on a bar along the top or the bottom, the country of
//! Proton's server while one carries it, a mark while Tailscale is up, and
//! the Wi-Fi signal in dBm and the connection's name, as their settings
//! say.

use std::f32::consts::{FRAC_PI_2, PI};
use std::time::Instant;

use renderer::shapes::{Arc, Sweep};
use renderer::{Circle, Point, Rgba, Scene};

use super::nm::Net;
use super::tailscale::Tailnet;
use super::vpn::{self, State, Vpns};
use super::{Network, text_w};
use crate::icons::symbols::{self, Symbol};
use crate::panel::Orientation;
use crate::widgets::{Align, Pen, toward_light};

/// Along the bar at the shipped size: between the picture and what follows
/// it, and between those, and the room at either end.
const GAP: f32 = 5.0;
const ROOM: f32 = 6.0;
/// The country's letters, of the size of the bar's text, smaller than the
/// name's, as they say less.
const COUNTRY: f32 = 0.8;
/// Tailscale's mark, of the picture's box, so that its dots span as much
/// as the shield's disc on the picture's corner does, and how opaque it is
/// of the picture's colour, faint, as a mesh carries no traffic of its own.
const MARK: f32 = 0.6;
const MARK_INK: f32 = 0.55;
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
    country: Option<String>,
    tailnet: bool,
    figure: Option<String>,
    name: Option<String>,
}

impl After {
    fn any(&self) -> bool {
        self.country.is_some() || self.tailnet || self.figure.is_some() || self.name.is_some()
    }
}

impl Network {
    fn after(&self, n: &Net, v: Option<&Vpns>) -> After {
        let along = self.orientation == Orientation::Horizontal;
        let tailnet = v.and_then(|v| v.tailscale.as_ref());
        After {
            country: (v.and_then(vpn::country_code).filter(|_| along)).map(str::to_owned),
            tailnet: tailnet.is_some_and(|t| t.state == State::Up) && along,
            figure: self.figure(n),
            name: self.label.then(|| Self::name(n)),
        }
    }

    /// None without NetworkManager, as the tray takes none without apps.
    pub(super) fn bar_length(&self) -> f32 {
        let Some(n) = self.net() else {
            return 0.0;
        };
        let after = self.after(&n, self.vpns().as_ref());
        let text =
            |t: &Option<String>, size: f32| t.as_ref().map_or(0.0, |t| GAP + text_w(t, size));
        let mark = if after.tailnet {
            GAP + MARK * self.side
        } else {
            0.0
        };
        let along = text(&after.country, self.size * COUNTRY)
            + mark
            + text(&after.figure, self.size)
            + text(&after.name, self.size);
        (self.side + 2.0 * ROOM + along) * self.k
    }

    pub(super) fn draw_bar(&self, scene: &mut Scene, center: Point, pen: &mut Pen) {
        let Some(n) = self.net() else {
            return;
        };
        let v = self.vpns();
        let after = self.after(&n, v.as_ref());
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
        // The shield sits on a disc of the bar's colour, which keeps it apart
        // from the picture under it.
        let exit = (v.as_ref())
            .and_then(|v| v.tailscale.as_ref())
            .and_then(Tailnet::exit_node);
        if n.vpn().is_some() || exit.is_some() {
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
        if let Some(code) = &after.country {
            let small = size * COUNTRY;
            x += GAP * k;
            let at = Point::new(x, center.y - pen.capitals(0.0, small));
            pen.write(scene, code, at, Align::Start, small, theme.primary);
            x += pen.width(code, small);
        }
        if after.tailnet {
            let side = MARK * slot;
            x += GAP * k;
            let at = Point::new(x + side / 2.0, center.y);
            pen.icon(scene, Symbol::Tailnet, at, side, rest.faded(MARK_INK));
            x += side;
        }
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
    use super::super::vpn;
    use super::*;
    use crate::config::{Config, NetworkSettings};
    use crate::icons::symbols::Drawn;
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

    fn accent() -> Rgba {
        with_pen(|pen| pen.theme.primary)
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

    /// The sample's VPNs without Tailscale, so that the country alone
    /// follows the picture.
    fn proton_up() -> Vpns {
        Vpns {
            tailscale: None,
            ..vpn::sample()
        }
    }

    /// The shapes in the accent that start right of every icon `w` draws.
    fn in_the_accent_after_the_picture(w: &Network) -> usize {
        let (scene, icons) = on_bar(w);
        let end = (icons.iter())
            .map(|d| d.center.x + d.side / 2.0)
            .fold(f32::MIN, f32::max);
        (scene.shapes.iter())
            .filter(|s| s.color() == accent() && s.bounds()[0].x >= end)
            .count()
    }

    #[test]
    fn the_bar_shows_the_country_while_a_proton_vpn_carries_the_traffic() {
        read(nm::sample());
        let w = network();
        let before = w.length();
        assert_eq!(in_the_accent_after_the_picture(&w), 0);
        vpn::tests::read(proton_up());
        assert!(w.length() > before);
        assert!(in_the_accent_after_the_picture(&w) > 0, "the code");
        let n = nm::sample();
        assert_eq!(
            w.after(&n, Some(&proton_up())).country.as_deref(),
            Some("DE")
        );
        let aside = Vpns {
            route: "eno2".into(),
            ..proton_up()
        };
        assert_eq!(w.after(&n, Some(&aside)).country, None, "up, but aside");
        let mut own = proton_up();
        own.profiles[0].server = None;
        assert_eq!(w.after(&n, Some(&own)).country, None, "not Proton's");
        let down = network_with(&Config::default().network, Orientation::Vertical);
        assert_eq!(down.after(&n, Some(&proton_up())).country, None);
    }

    #[test]
    fn the_bar_shows_tailscale_s_mark_while_it_is_up() {
        read(nm::sample());
        let w = network();
        let marks = |w: &Network| {
            let (_, icons) = on_bar(w);
            (icons.iter())
                .filter(|d| d.symbol == Symbol::Tailnet)
                .map(|d| (d.side, d.color))
                .collect::<Vec<_>>()
        };
        let mut up = vpn::sample();
        up.profiles.clear();
        vpn::tests::read(up.clone());
        let side = MARK * w.side * w.k;
        assert_eq!(marks(&w), [(side, ink().faded(MARK_INK))], "faint");
        let with_mark = w.length();
        let mut down = up.clone();
        (down.tailscale.as_mut().unwrap()).state = State::Down;
        vpn::tests::read(down);
        assert_eq!(marks(&w), []);
        assert!(w.length() < with_mark);
        vpn::tests::read(up);
        let side_bar = network_with(&Config::default().network, Orientation::Vertical);
        assert_eq!(marks(&side_bar), [], "on a bar down a side");
    }
}
