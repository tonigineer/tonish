//! The network on the bar: the connection's picture, the wire, the Wi-Fi
//! sonar, which for an icon set is the set's own Wi-Fi, or offline, with a shield on its corner while a VPN or
//! Tailscale's exit node carries the traffic, and Tailscale's mark while
//! Tailscale is up; then, on a bar along the top or the bottom, the Wi-Fi
//! signal in dBm and the connection's name, as their settings say. The
//! country of Proton's server shows in the hover and on the panel.

use std::f32::consts::{FRAC_PI_2, PI};
use std::time::Instant;

use renderer::shapes::{Arc, Sweep};
use renderer::{Circle, Point, Rgba, Scene};

use super::nm::Net;
use super::tailscale::Tailnet;
use super::vpn::{State, Vpns};
use super::{Network, text_w};
use crate::icons::sets::IconSet;
use crate::icons::symbols::Symbol;
use crate::panel::Orientation;
use crate::widgets::icon_badge::{self, Inside};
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
        let (before, past) = self.badge_room(&n, &after);
        (before + self.side + past + 2.0 * ROOM + along) * self.k
    }

    /// The badges on the picture, the first on top: the shield while a
    /// VPN or Tailscale's exit node carries the traffic, since the
    /// traffic's way out matters more, then Tailscale's mark while it is
    /// up.
    fn badges(n: &Net, v: Option<&Vpns>) -> Vec<(icon_badge::Kind, Symbol)> {
        let tailnet = v.and_then(|v| v.tailscale.as_ref());
        let shield = n.vpn().is_some() || tailnet.and_then(Tailnet::exit_node).is_some();
        let up = tailnet.is_some_and(|t| t.state == State::Up);
        [
            shield.then_some((icon_badge::Kind::Vpn, Symbol::Shield)),
            up.then_some((icon_badge::Kind::Tailnet, Symbol::Tailnet)),
        ]
        .into_iter()
        .flatten()
        .collect()
    }

    /// Along the bar, before the zoom, the room the badges take before the
    /// picture and after it: none on a side where they fit in the room the
    /// widget keeps beside the picture anyway, so that one badge at the
    /// shipped size moves nothing as it comes and goes; and where they
    /// reach past it, as two do, all they reach, as the sound keeps for its
    /// apps, so that the text keeps its gap after them.
    fn badge_room(&self, n: &Net, after: &After) -> (f32, f32) {
        let shown = Self::badges(n, super::vpn::vpns().as_ref()).len();
        if shown == 0 {
            return (0.0, 0.0);
        }
        let (before, past) = self.reach[shown - 1];
        let room = |reach: f32, beside: f32| if reach > beside { reach } else { 0.0 };
        let beside = if after.any() { GAP } else { ROOM };
        (room(before, ROOM), room(past, beside))
    }

    pub(super) fn draw_bar(&self, scene: &mut Scene, center: Point, pen: &mut Pen) {
        let Some(n) = self.net() else {
            return;
        };
        let v = super::vpn::vpns();
        let after = self.after(&n);
        let k = self.k;
        let slot = self.side * k;
        let (before, past) = self.badge_room(&n, &after);
        // From the start along the bar, after the badges' room before it,
        // and in the bar's middle across.
        let along = |middle: f32| {
            let start = middle - self.bar_length() / 2.0 + ROOM * k;
            start + before * k + slot / 2.0
        };
        let c = match self.orientation {
            Orientation::Horizontal => Point::new(along(center.x), center.y),
            Orientation::Vertical => Point::new(center.x, along(center.y)),
        };
        let theme = pen.theme;
        let up = n.primary().is_some();
        let rest = pen.icons.rest(theme);
        let ink = if up { rest } else { rest.faded(0.5) };
        let sonar = Self::sonar(&n);
        self.send_wave(sonar);
        match sonar {
            Some(arcs) if pen.icons.set == IconSet::Tonish => {
                self.draw_sonar(scene, c, slot, arcs, ink, pen);
            }
            Some(arcs) => self.draw_set_sonar(scene, c, slot, arcs, ink, pen),
            None => pen.icon(scene, Self::symbol(&n), c, slot, ink),
        }
        let badges = (Self::badges(&n, v.as_ref()).into_iter())
            .map(|(kind, symbol)| (Inside::Symbol(symbol), icon_badge::color(pen, kind)))
            .collect();
        icon_badge::stack(scene, pen, c, slot, self.orientation, badges);
        let size = self.size * k;
        let mut x = c.x + slot / 2.0 + past * k;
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
    /// front passes. Drawn with shapes rather than as an icon, for the wave
    /// to light one arc at a time.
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

    /// The sonar as an icon set draws it: the set's own Wi-Fi with `arcs`
    /// lit, in a box `side` square round `c`. A set's drawing is one
    /// picture, whose arcs tonish can't tell apart, so the wave lights the
    /// whole of it, rising and falling once over the time its front takes.
    /// A set in its own colours takes no colour, and so shows no wave.
    fn draw_set_sonar(
        &self,
        scene: &mut Scene,
        c: Point,
        side: f32,
        arcs: u8,
        ink: Rgba,
        pen: &Pen,
    ) {
        let run = (self.wave.get()).map(|at| at.elapsed().as_secs_f32() / WAVE);
        let swell = run
            .filter(|&run| run < 1.0)
            .map_or(0.0, |run| (PI * run).sin());
        let color = toward_light(ink, WAVE_LIT * swell, pen.theme);
        pen.icon(scene, Symbol::Wifi(arcs), c, side, color);
    }
}

#[cfg(test)]
mod tests {
    use renderer::Scene;

    use super::super::nm::tests::{on_wifi, read};
    use super::super::nm::{self, State as Link};
    use super::super::tests::{network, network_in, network_with};
    use super::super::vpn::{self, Vpns};
    use super::*;
    use crate::config::{BadgeCorner, Config, NetworkSettings};
    use crate::icons::badge as glyphs;
    use crate::icons::symbols::{self, Drawn};
    use crate::panel::Orientation;
    use crate::testing::{until, with_pen};
    use crate::widgets::Widget;

    /// What `w` draws on the bar round (100, 20), and the icons among it.
    fn on_bar(w: &Network) -> (Scene, Vec<Drawn>) {
        on_bar_at(w, badge_corner())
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

    /// What `w` draws on the bar round (100, 20) with the icons in `set`,
    /// and the icons among it.
    fn on_bar_in(w: &Network, set: IconSet) -> (Scene, Vec<Drawn>) {
        symbols::drawn(|| {
            with_pen(|pen| {
                pen.icons.set = set;
                let mut scene = Scene::new();
                w.draw(&mut scene, Point::new(100.0, 20.0), pen);
                scene
            })
        })
    }

    /// One picture, the set's Wi-Fi with as many arcs as the signal lights,
    /// in place of the dot and the arcs tonish draws as shapes.
    #[test]
    fn with_a_set_the_sonar_is_the_set_s_wi_fi() {
        let ink = ink();
        for set in IconSet::ALL.into_iter().skip(1) {
            for (signal, lit) in [(5, 0), (30, 1), (50, 2), (82, 3)] {
                read(on_wifi(signal));
                let (scene, icons) = on_bar_in(&network(), set);
                let drawn: Vec<_> = (icons.iter()).map(|d| (d.symbol, d.set, d.color)).collect();
                assert_eq!(
                    drawn,
                    [(Symbol::Wifi(lit), set, ink)],
                    "{set:?} at {signal}"
                );
                let shapes = scene.shapes.iter().filter(|s| s.pixels().is_none());
                assert_eq!(shapes.count(), 0, "{set:?} at {signal}: shapes of tonish's");
            }
        }
    }

    /// A set's Wi-Fi is one picture, so the wave lights all of it at once,
    /// rising from the colour at rest and falling back to it.
    #[test]
    fn a_wave_lights_the_set_s_wi_fi_whole() {
        let (ink, set) = (ink(), IconSet::Lucide);
        let w = network();
        let color = |w: &Network| on_bar_in(w, set).1[0].color;
        read(on_wifi(82));
        assert_eq!(color(&w), ink, "the first draw");
        assert!(!w.moving());
        read(on_wifi(30));
        assert_eq!(on_bar_in(&w, set).1.len(), 1);
        assert!(w.moving(), "one arc where there were three");
        assert!(until(|| !w.moving() || color(&w) != ink));
        assert!(w.moving(), "it never lit");
        assert!(until(|| !w.moving()));
        assert_eq!(color(&w), ink, "it has passed");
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

    /// The picture, the first icon `w` draws, and tonish's glyph of
    /// `symbol` in a badge on it, if one is drawn.
    fn badge(w: &Network, symbol: Symbol) -> (Scene, Drawn, Option<glyphs::Drawn>) {
        let ((scene, icons), marks) = glyphs::drawn(|| on_bar(w));
        let glyph = glyphs::glyph(symbol).unwrap();
        let on = marks.iter().find(|d| d.glyph == glyph).copied();
        (scene, icons[0], on)
    }

    /// Where a badge seats `glyph` on `corner` of `picture`.
    fn seat(picture: Drawn, corner: BadgeCorner, glyph: glyphs::Drawn) -> Point {
        let at = icon_badge::corner(picture.center, picture.side, corner);
        glyphs::seat(at, glyph.side, 1.0)
    }

    fn color(kind: icon_badge::Kind) -> Rgba {
        with_pen(|pen| icon_badge::color(pen, kind))
    }

    /// The corner the icons' settings give their badges.
    fn badge_corner() -> BadgeCorner {
        with_pen(|pen| pen.icons.badge_corner)
    }

    #[test]
    fn the_vpn_s_badge_sits_on_the_badges_corner() {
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
            assert_eq!(
                shield.center,
                seat(picture, badge_corner(), shield),
                "{why}"
            );
            assert_eq!(shield.color, surface, "{why}: cut out of its disc");
            let vpn = color(icon_badge::Kind::Vpn);
            assert!(scene.shapes.iter().any(|s| s.color() == vpn), "{why}");
        }
    }

    /// On a bar along the top and down a side alike.
    #[test]
    fn tailscale_s_mark_sits_on_the_badges_corner_while_it_is_up() {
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
            assert_eq!(mark.center, seat(picture, badge_corner(), mark));
            assert!(scene.shapes.iter().any(|s| s.color() == tailnet));
            assert_eq!(badge(&w, Symbol::Shield).2, None, "no exit node");
            vpn::tests::read(down.clone());
            let (scene, _, mark) = badge(&w, Symbol::Tailnet);
            assert_eq!(mark, None, "down");
            assert!(!scene.shapes.iter().any(|s| s.color() == tailnet));
        }
    }

    /// Through Tailscale's exit node: the shield in the corner, drawn last
    /// so that it lies on top, since the traffic's way out matters more,
    /// and Tailscale's mark peeking out from under it, away from the
    /// picture.
    #[test]
    fn the_shield_and_tailscale_s_mark_stack_in_the_corner_the_shield_on_top() {
        read(nm::sample());
        let mut exit = tailscale_up();
        (exit.tailscale.as_mut().unwrap()).machines[0].exit = true;
        vpn::tests::read(exit);
        for corner in [BadgeCorner::TopLeft, BadgeCorner::BottomRight] {
            let w = network_on(&Config::default().network, corner);
            let ((_, icons), marks) = glyphs::drawn(|| on_bar_at(&w, corner));
            let ([picture], [mark, shield]) = (&icons[..], &marks[..]) else {
                panic!("{icons:?} {marks:?}");
            };
            assert_eq!(
                (Some(mark.glyph), Some(shield.glyph)),
                (
                    glyphs::glyph(Symbol::Tailnet),
                    glyphs::glyph(Symbol::Shield)
                )
            );
            assert_eq!(shield.center, seat(*picture, corner, *shield), "{corner:?}");
            assert_eq!(mark.center.y, shield.center.y, "{corner:?}");
            let away = mark.center.x - shield.center.x;
            let left = corner == BadgeCorner::TopLeft;
            assert!(if left { away < 0.0 } else { away > 0.0 }, "{corner:?}");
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
        let (_, reach) =
            with_pen(|pen| icon_badge::reach(&pen.icons, picture.side, Orientation::Horizontal, 1));
        let ring = picture.center.x + picture.side / 2.0 + reach;
        let end = (scene.shapes.iter())
            .map(|s| s.bounds()[1].x)
            .fold(f32::MIN, f32::max);
        assert!(end <= ring, "{end} past {ring}");
    }

    /// The network on a bar along the top with `settings`, its badges on
    /// `corner`.
    fn network_on(settings: &NetworkSettings, corner: BadgeCorner) -> Network {
        network_in(settings, Orientation::Horizontal, |icons| {
            icons.badge_corner = corner;
        })
    }

    /// What `w` draws on the bar round (100, 20), its badges on `corner`,
    /// and the icons among it.
    fn on_bar_at(w: &Network, corner: BadgeCorner) -> (Scene, Vec<Drawn>) {
        symbols::drawn(|| {
            with_pen(|pen| {
                pen.icons.badge_corner = corner;
                let mut scene = Scene::new();
                w.draw(&mut scene, Point::new(100.0, 20.0), pen);
                scene
            })
        })
    }

    /// Beside the picture, on the corner's side. One badge at the shipped
    /// size fits in the room the widget keeps there anyway, and takes
    /// none, so that nothing moves as it comes and goes. Two reach past
    /// it, and take all they reach, so that they stay inside the widget
    /// and clear of the dBm after them.
    #[test]
    fn one_badge_takes_no_room_and_two_all_they_reach_on_the_corner_s_side() {
        let shown = NetworkSettings {
            signal: true,
            ..Config::default().network
        };
        let mut wifi = on_wifi(82);
        wifi.dbm = Some(-56);
        read(wifi);
        let none = Vpns {
            tailscale: None,
            profiles: Vec::new(),
            ..vpn::sample()
        };
        let mut both = vpn::sample();
        (both.tailscale.as_mut().unwrap()).machines[0].exit = true;
        let surface = with_pen(|pen| pen.theme.surface);
        let boxes = |scene: &Scene| -> Vec<[Point; 2]> {
            scene.shapes.iter().map(|s| s.bounds()).collect()
        };
        let text = |scene: &Scene| -> Vec<[Point; 2]> {
            (scene.shapes.iter())
                .filter(|s| s.coverage().is_some())
                .map(|s| s.bounds())
                .collect()
        };
        for corner in [BadgeCorner::BottomLeft, BadgeCorner::BottomRight] {
            for settings in [&Config::default().network, &shown] {
                let w = network_on(settings, corner);
                let of = format!("{corner:?}, the dBm {}", settings.signal);
                vpn::tests::read(none.clone());
                let (plain, _) = on_bar_at(&w, corner);
                let length = w.length();
                vpn::tests::read(tailscale_up());
                let (one, _) = on_bar_at(&w, corner);
                assert_eq!(w.length(), length, "{of}: one");
                assert_eq!(boxes(&one)[..4], boxes(&plain)[..4], "{of}: the sonar");
                assert_eq!(text(&one), text(&plain), "{of}: the dBm");
                vpn::tests::read(both.clone());
                let (two, _) = on_bar_at(&w, corner);
                let (before, after) = w.reach[1];
                assert!(before + after > 0.0, "{of}");
                assert_eq!(w.length(), length + (before + after) * w.k, "{of}: two");
                let rings = (two.shapes.iter()).filter(|s| s.color() == surface);
                let (start, end) = rings.fold((f32::MAX, f32::MIN), |(a, b), s| {
                    let [p0, p1] = s.bounds();
                    (a.min(p0.x), b.max(p1.x))
                });
                let half = w.length() / 2.0;
                assert!(start >= 100.0 - half && end <= 100.0 + half, "{of}");
                if let Some([figure, _]) = text(&two).first() {
                    assert!(figure.x > end, "{of}: {} by {end}", figure.x);
                }
            }
        }
    }

    /// The network on a bar down a side with the shipped settings, its
    /// badges on `corner`.
    fn down_a_side(corner: BadgeCorner) -> Network {
        let shipped = Config::default().network;
        network_in(&shipped, Orientation::Vertical, |icons| {
            icons.badge_corner = corner;
        })
    }

    /// Through Tailscale's exit node: the shield on the picture's corner
    /// and Tailscale's mark a peek further along the bar, down from a
    /// bottom corner and up from a top one, and neither to the side.
    #[test]
    fn down_a_side_two_badges_fan_along_the_bar_and_the_picture_stays_in_its_middle() {
        read(nm::sample());
        let mut exit = tailscale_up();
        (exit.tailscale.as_mut().unwrap()).machines[0].exit = true;
        vpn::tests::read(exit);
        for corner in [BadgeCorner::TopLeft, BadgeCorner::BottomRight] {
            let w = down_a_side(corner);
            let ((_, icons), marks) = glyphs::drawn(|| on_bar_at(&w, corner));
            let ([picture], [mark, shield]) = (&icons[..], &marks[..]) else {
                panic!("{icons:?} {marks:?}");
            };
            assert_eq!(picture.center.x, 100.0, "{corner:?}");
            assert_eq!(shield.center, seat(*picture, corner, *shield), "{corner:?}");
            assert_eq!(mark.center.x, shield.center.x, "{corner:?}");
            let away = mark.center.y - shield.center.y;
            let top = corner == BadgeCorner::TopLeft;
            assert!(if top { away < 0.0 } else { away > 0.0 }, "{corner:?}");
        }
    }

    /// One badge at the shipped size fits in the room the widget keeps at
    /// its ends anyway, and takes none. Two reach past it along the bar,
    /// and the widget grows by all they reach, on the corner's side alone,
    /// so that they stay inside it.
    #[test]
    fn down_a_side_the_widget_is_as_long_as_its_badges_reach() {
        read(nm::sample());
        let none = Vpns {
            tailscale: None,
            profiles: Vec::new(),
            ..vpn::sample()
        };
        let mut both = vpn::sample();
        (both.tailscale.as_mut().unwrap()).machines[0].exit = true;
        let surface = with_pen(|pen| pen.theme.surface);
        for corner in [BadgeCorner::TopRight, BadgeCorner::BottomRight] {
            let w = down_a_side(corner);
            vpn::tests::read(none.clone());
            let length = w.length();
            vpn::tests::read(tailscale_up());
            assert_eq!(w.length(), length, "{corner:?}: one");
            vpn::tests::read(both.clone());
            let (two, icons) = on_bar_at(&w, corner);
            let (before, after) = w.reach[1];
            let top = corner == BadgeCorner::TopRight;
            assert_eq!((before > 0.0, after > 0.0), (top, !top), "{corner:?}");
            assert_eq!(
                w.length(),
                length + (before + after) * w.k,
                "{corner:?}: two"
            );
            let half = w.length() / 2.0;
            let picture = icons[0];
            let from_start = picture.center.y - picture.side / 2.0 - (20.0 - half);
            assert!(
                (from_start - (ROOM + before) * w.k).abs() < 1e-3,
                "{corner:?}: {from_start}"
            );
            let rings = (two.shapes.iter()).filter(|s| s.color() == surface);
            let (start, end) = rings.fold((f32::MAX, f32::MIN), |(a, b), s| {
                let [p0, p1] = s.bounds();
                (a.min(p0.y), b.max(p1.y))
            });
            assert!(start >= 20.0 - half && end <= 20.0 + half, "{corner:?}");
        }
    }
}
