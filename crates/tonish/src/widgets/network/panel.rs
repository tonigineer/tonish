//! The network's panel: its band, with the route the internet's traffic
//! takes under the title and the connection's signal and the ping beside
//! it, three tiles under it, the connection, the VPN and Tailscale, each
//! lit while it is up, and under them the page of the tile last pressed,
//! which slides in from the side of its tile.
//!
//! The three pages are one height, the VPN's, so that the card never
//! resizes as a page turns, and each page's list scrolls in the room the
//! page leaves it.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use renderer::{Point, Rgba, RoundedRect, Shape};

use super::nm::{Kind, Net};
use super::tailscale::{self, Tailnet};
use super::vpn::{self, State, Vpns};
use super::{Network, connection};
use crate::fonts::Family;
use crate::icons::symbols::Symbol;
use crate::motion::ease;
use crate::sync::lock;
use crate::units;
use crate::widgets::Align;
use crate::widgets::lines::ROW;
use crate::widgets::sheet::{self, BAND, INSET, PAD, SPACE, Sheet};

/// The panel at the shipped size: its width, as the other panels with two
/// figures have it; the tiles' height; a tile's title, and the room under
/// its last row; a line typed on, the VPN's search and the Wi-Fi password
/// alike; and the room under the page.
pub(super) const WIDTH: f32 = sheet::PAIR_WIDTH;
const TILES: f32 = 66.0;
pub(super) const TITLE: f32 = 30.0;
pub(super) const TILE_FOOT: f32 = 6.0;
pub(super) const FIELD: f32 = 34.0;
const FOOT: f32 = 16.0;
/// How many rows of the VPN's list show at once, under its title and the
/// search, which sets every page's height. The half row shows that the
/// list goes on. Each row more makes every page a row taller, and the
/// panel already takes almost half of a 1080 px screen at a zoom of 1.25.
const SEEN: f32 = 3.5;
/// Where a page starts and ends down the panel, at the shipped size.
pub(super) const TOP: f32 = BAND + TILES + SPACE;
pub(super) const BOTTOM: f32 = TOP + TITLE + FIELD + SEEN * ROW + TILE_FOOT;
/// How long a page takes to slide in.
const TURN: Duration = Duration::from_millis(280);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Page {
    Connection,
    Vpn,
    Tailscale,
}

impl Page {
    const ALL: [Page; 3] = [Page::Connection, Page::Vpn, Page::Tailscale];
}

/// The page open, or the one last open in this run, which the panel opens
/// on again; the VPN's before any, since its countries are what the panel
/// is opened for most. Kept apart from the widget, which is made again for
/// new settings, and for [`super::key`], which has none.
static PAGE: Mutex<Page> = Mutex::new(Page::Vpn);

pub(super) fn page() -> Page {
    *lock(&PAGE)
}

/// What a press on the panel is on: a tile, or a row of the page open.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Hit {
    Tile(Page),
    Connection(connection::Hit),
    Vpn(vpn::Hit),
    Tailscale(tailscale::Hit),
}

/// What the panel shows: the network, and the VPNs and Tailscale as the
/// VPN's reader read them, once it has.
pub(super) struct Seen {
    pub net: Net,
    pub vpns: Option<Vpns>,
}

/// The panel's height at the shipped size, whichever page is open.
pub(super) const HEIGHT: f32 = BOTTOM + FOOT;

/// Each tile's left and right across the panel, at the shipped size.
fn tile_span(page: Page) -> (f32, f32) {
    let w = (WIDTH - 2.0 * INSET - 2.0 * SPACE) / 3.0;
    let i = Page::ALL.iter().position(|p| *p == page).unwrap_or(0) as f32;
    let x0 = INSET + i * (w + SPACE);
    (x0, x0 + w)
}

/// The tile at `x`, `y` across and down the panel at the shipped size.
pub(super) fn tile_at(x: f32, y: f32) -> Option<Page> {
    if !(BAND..BAND + TILES).contains(&y) {
        return None;
    }
    (Page::ALL.into_iter()).find(|&p| {
        let (x0, x1) = tile_span(p);
        (x0..x1).contains(&x)
    })
}

/// The route the internet's traffic takes, in the system's names: the
/// device it leaves this machine by, then the VPN's server or Tailscale's
/// exit node it goes through, if it does, then the internet.
pub(super) fn route(seen: &Seen) -> String {
    let Some(d) = seen.net.primary() else {
        return "Offline".into();
    };
    let mut hops = vec![d.name.clone()];
    let v = seen.vpns.as_ref();
    let carrier = v.and_then(|v| v.active().filter(|_| v.carries()));
    let exit = v
        .and_then(|v| v.tailscale.as_ref())
        .and_then(Tailnet::exit_node);
    if let Some(p) = carrier {
        hops.push(p.proton().unwrap_or(&p.name).to_owned());
    } else if let Some(m) = exit {
        hops.push(m.name.clone());
    }
    hops.push("internet".into());
    hops.join(" → ")
}

/// The band's figures, each its name, the figure and what says more under
/// it: the connection's signal, Wi-Fi's in dBm, or as a share where the
/// kernel's dBm isn't read, over the network's name, or a wired link's
/// speed over its interface's; and `ping`, the traffic's last ping with its
/// rating, over the rating.
pub(super) fn figures(
    n: &Net,
    ping: Option<(String, &str)>,
) -> [(&'static str, String, String); 2] {
    let none = || "–".to_owned();
    let signal = match n.primary() {
        Some(d) if d.kind == Kind::Wired => {
            let speed = d.speed.map_or_else(none, units::speed);
            ("Link", speed, d.name.clone())
        }
        Some(_) => {
            let share = || n.signal().map(|s| format!("{s}%"));
            let signal = n.dbm.map(units::dbm).or_else(share).unwrap_or_else(none);
            ("Signal", signal, Network::name(n))
        }
        None => ("Signal", none(), "no connection".to_owned()),
    };
    let (ping, rating) = match ping {
        Some((ping, rating)) => (ping, rating.to_owned()),
        None => (none(), "the traffic's ping is off".to_owned()),
    };
    [signal, ("Ping", ping, rating)]
}

impl Network {
    /// Leaves the page shown for `page`, sliding.
    pub(super) fn turn(&self, page: Page) {
        let before = std::mem::replace(&mut *lock(&PAGE), page);
        if before != page {
            self.turned.set(Some((before, Instant::now())));
        }
    }

    /// How far the turn to the page shown has come, from 0 to 1, and the
    /// page it turns from while it does.
    fn turning(&self) -> (Option<Page>, f32) {
        let Some((from, at)) = self.turned.get() else {
            return (None, 1.0);
        };
        let e = ease(at.elapsed().as_secs_f32() / TURN.as_secs_f32());
        ((e < 1.0).then_some(from), e)
    }

    /// Whether a page is on its way in.
    pub(super) fn turns(&self) -> bool {
        self.turning().0.is_some()
    }

    /// What a press at `x`, `y` across and down the panel at the shipped
    /// size is on.
    pub(super) fn hit(&self, seen: &Seen, x: f32, y: f32) -> Option<Hit> {
        if !(INSET..=WIDTH - INSET).contains(&x) {
            return None;
        }
        if let Some(page) = tile_at(x, y) {
            return Some(Hit::Tile(page));
        }
        let v = seen.vpns.as_ref();
        match page() {
            Page::Connection => connection::hit(&seen.net, y).map(Hit::Connection),
            Page::Vpn => v.and_then(|v| vpn::hit(v, y)).map(Hit::Vpn),
            Page::Tailscale => v.and_then(|v| tailscale::hit(v, y)).map(Hit::Tailscale),
        }
    }

    pub(super) fn draw_card(&self, s: &mut Sheet, seen: &Seen, lit: Option<Hit>) {
        // The traffic's ping rather than one of the panel's own: the traffic
        // pings already, to the host and at the pace the settings give it,
        // and a ping the user turned off stays off. It needs no wake of its
        // own either: the traffic pings only while a bar holds it, and its
        // slide on the bar draws every open panel again each tenth of a
        // second.
        let figures = figures(&seen.net, crate::widgets::net::ping());
        let colors = [s.pen.theme.primary, s.pen.theme.secondary];
        let pair = [0, 1].map(|i| {
            let (name, figure, under) = &figures[i];
            (*name, figure.as_str(), under.as_str(), colors[i])
        });
        let route = route(seen);
        let title = (Self::symbol(&seen.net), "Network", Some(route.as_str()));
        let big = s.g(sheet::PAIR_BIG);
        s.band(title, &pair, Family::Sans.into(), big);
        let (from, e) = self.turning();
        let page = page();
        for p in Page::ALL {
            let shown = if p == page {
                e
            } else if from == Some(p) {
                1.0 - e
            } else {
                0.0
            };
            draw_tile(s, seen, p, shown, lit == Some(Hit::Tile(p)));
        }
        let at = |p: Page| Page::ALL.iter().position(|q| *q == p);
        let way = if at(page) > from.and_then(at) {
            1.0
        } else {
            -1.0
        };
        let window = [
            s.at(s.p0.x, TOP - SPACE / 2.0),
            s.at(s.p0.x + s.g(WIDTH), BOTTOM),
        ];
        let old = from.map(|from| move |s: &mut Sheet| draw_page(s, seen, from, None));
        let new = |s: &mut Sheet| draw_page(s, seen, page, lit);
        sheet::turn(s, window, (way, e), old, new);
    }
}

fn draw_page(s: &mut Sheet, seen: &Seen, page: Page, lit: Option<Hit>) {
    match page {
        Page::Connection => {
            let lit = lit.and_then(|h| match h {
                Hit::Connection(h) => Some(h),
                _ => None,
            });
            connection::draw(s, &seen.net, lit);
        }
        Page::Vpn => {
            let lit = lit.and_then(|h| match h {
                Hit::Vpn(h) => Some(h),
                _ => None,
            });
            vpn::draw(s, seen.vpns.as_ref(), lit);
        }
        Page::Tailscale => {
            let lit = lit.and_then(|h| match h {
                Hit::Tailscale(h) => Some(h),
                _ => None,
            });
            tailscale::draw(s, seen.vpns.as_ref(), lit);
        }
    }
}

/// What a tile shows of `page`: its picture, its word, its state in a few
/// words, and whether that is up.
fn tile_of(seen: &Seen, page: Page) -> (Symbol, &'static str, String, bool) {
    match page {
        Page::Connection => {
            let n = &seen.net;
            let word = match n.primary().map(|d| d.kind) {
                Some(Kind::Wired) => "Wired",
                Some(_) => "Wi-Fi",
                None => "Offline",
            };
            let state = match n.primary() {
                Some(_) => Network::name(n),
                None => "no connection".into(),
            };
            (Network::symbol(n), word, state, n.primary().is_some())
        }
        Page::Vpn => {
            let Some(v) = &seen.vpns else {
                return (Symbol::Unguarded, "VPN", "…".into(), false);
            };
            let state = match (&v.pending, v.active()) {
                (Some(_), _) => "connecting…".into(),
                (None, Some(p)) => {
                    let name = p.proton().unwrap_or(&p.name);
                    vpn::country(v, name).unwrap_or_else(|| name.to_owned())
                }
                (None, None) if !v.connects() => "set up".into(),
                (None, None) => "off".into(),
            };
            let up = v.active().is_some_and(|p| p.state == State::Up);
            (vpn::symbol(v), "VPN", state, up)
        }
        Page::Tailscale => {
            let t = seen.vpns.as_ref().and_then(|v| v.tailscale.as_ref());
            let going =
                (seen.vpns.as_ref()).and_then(|v| v.pending.as_deref()) == Some(tailscale::NAME);
            let state = match t {
                None if seen.vpns.is_none() => "…".into(),
                None => "not installed".into(),
                Some(_) if going => "…".into(),
                Some(t) if t.state == State::Up => {
                    format!("{} of {} on", t.online(), t.machines.len())
                }
                Some(t) if t.state == State::Going => "starting…".into(),
                Some(_) => "off".into(),
            };
            let up = t.is_some_and(|t| t.state == State::Up);
            (Symbol::Tailnet, "Tailscale", state, up)
        }
    }
}

/// `page`'s tile in the row under the band: in the accent while what it
/// stands for is up, ringed `shown` of the way while its page is open, and
/// lit under the pointer.
fn draw_tile(s: &mut Sheet, seen: &Seen, page: Page, shown: f32, lit: bool) {
    let (picture, word, state, up) = tile_of(seen, page);
    let accent = s.pen.theme.primary;
    let (x0, x1) = tile_span(page);
    let (x0, x1) = (s.p0.x + s.g(x0), s.p0.x + s.g(x1));
    let (p0, p1) = (s.at(x0, BAND), s.at(x1, BAND + TILES));
    let radii = [s.g(10.0); 4];
    let fill = match (up, lit) {
        (true, _) => accent.faded((if lit { 0.22 } else { 0.16 }) * s.fade),
        (false, true) => s.ink(0.08),
        (false, false) => s.ink(0.045),
    };
    let rect = RoundedRect {
        p0,
        p1,
        radii,
        color: fill,
    };
    s.scene.push(rect);
    if shown > 0.0 {
        let edge = if up { accent } else { s.pen.theme.on_surface };
        let ring = RoundedRect {
            color: Rgba::from_hex(0, 0.0),
            ..rect
        };
        let color = edge.faded(0.55 * shown * s.fade);
        s.scene.push(ring.outline(1.5, color));
    }
    let pad = s.g(12.0);
    let ink = if up { s.faded(accent) } else { s.ink(0.55) };
    let side = s.g(18.0);
    let c = Point::new(x0 + pad + side / 2.0, s.p0.y + s.g(BAND + 21.0));
    s.pen.icon(s.scene, picture, c, side, ink);
    let room = x1 - x0 - 2.0 * pad;
    let size = s.g(11.5);
    let word = s.pen.fit_in(Family::Sans, word, room, size);
    let at = s.at(x0 + pad, BAND + 41.0);
    let ink = if up { s.faded(accent) } else { s.ink(0.92) };
    s.pen.write(s.scene, &word, at, Align::Start, size, ink);
    let small = s.g(9.5);
    let state = s.pen.fit_in(Family::Sans, &state, room, small);
    let at = s.at(x0 + pad, BAND + 54.0);
    let ink = s.ink(0.5);
    s.pen.write(s.scene, &state, at, Align::Start, small, ink);
}

// ── A page's list ────────────────────────────────────────────────────────────

/// A page's list, which scrolls in a window from `top` to `bottom` down
/// the panel at the shipped size: its rows, each at its top in the list and
/// as high as it is, and how high they all are.
pub(super) struct List<H> {
    pub top: f32,
    pub bottom: f32,
    pub rows: Vec<(H, f32, f32)>,
    pub content: f32,
}

impl<H: Copy> List<H> {
    /// From `top` to `bottom`, the rows `rows`, each with its height, one
    /// under another.
    pub fn new(top: f32, bottom: f32, rows: impl IntoIterator<Item = (H, f32)>) -> Self {
        let mut y = 0.0;
        let rows = (rows.into_iter())
            .map(|(h, height)| {
                let row = (h, y, height);
                y += height;
                row
            })
            .collect();
        Self {
            top,
            bottom,
            rows,
            content: y,
        }
    }

    /// How far it scrolls at most.
    fn most(&self) -> f32 {
        (self.content - (self.bottom - self.top)).max(0.0)
    }

    /// The row at `y` down the panel, scrolled `scroll` down, if `y` is in
    /// the window.
    pub fn at(&self, y: f32, scroll: f32) -> Option<H> {
        if !(self.top..self.bottom).contains(&y) {
            return None;
        }
        let y = y - self.top + scroll.min(self.most());
        (self.rows.iter())
            .find(|&&(_, top, h)| y >= top && y < top + h)
            .map(|&(h, ..)| h)
    }

    /// Scrolls `scroll` a row for each of the wheel's `steps`, as far as
    /// the end. Returns whether it moved.
    pub fn scroll(&self, scroll: &Mutex<f32>, steps: f32) -> bool {
        let mut scroll = lock(scroll);
        let before = *scroll;
        *scroll = (before + steps * ROW).clamp(0.0, self.most());
        *scroll != before
    }

    /// Each row in the window, scrolled `scroll` down, by `row`, given its
    /// top down the panel, clipped to the window, whose ends fade where the
    /// list goes on past them, and a thumb at the tile's right while the
    /// list is higher than the window.
    pub fn draw(&self, s: &mut Sheet, scroll: f32, mut row: impl FnMut(&mut Sheet, H, f32, f32)) {
        let most = self.most();
        let scroll = scroll.min(most);
        let (left, right) = (s.left(), s.right());
        let window = [s.at(left, self.top), s.at(right, self.bottom)];
        // Each end fades only as far as the list goes on past it, so that
        // the first and the last rows stand clear at the ends.
        let fade = [
            0.0,
            s.g(scroll.clamp(0.0, 8.0)),
            0.0,
            s.g((most - scroll).clamp(0.0, 16.0)),
        ];
        let before = sheet::clip(s.scene, window, fade);
        for &(h, y, height) in &self.rows {
            let top = self.top + y - scroll;
            if top + height > self.top && top < self.bottom {
                row(s, h, top, height);
            }
        }
        s.scene.set_window(before);
        if most > 0.0 {
            let view = self.bottom - self.top;
            let track = s.g(view);
            let thumb = track * view / self.content;
            let y0 = s.p0.y + s.g(self.top) + (track - thumb) * (scroll / most);
            let x = s.right() - s.g(4.0);
            s.scene.push(RoundedRect {
                p0: Point::new(x - 1.5, y0),
                p1: Point::new(x + 1.5, y0 + thumb),
                radii: [1.5; 4],
                color: s.ink(0.25),
            });
        }
    }
}

/// A small heading over a group of a list's rows, such as the VPN's Recent,
/// from `top` down the panel at the shipped size, `h` high.
pub(super) fn draw_group(s: &mut Sheet, top: f32, h: f32, name: &str) {
    let size = s.g(9.0);
    let middle = s.p0.y + s.g(top + h / 2.0 + 2.0);
    let at = Point::new(s.left() + s.g(PAD), middle - s.pen.capitals(0.0, size));
    let ink = s.ink(0.42);
    s.pen.write(s.scene, name, at, Align::Start, size, ink);
}

#[cfg(test)]
mod tests {
    use renderer::Scene;

    use super::super::nm::tests::{on_wifi, read};
    use super::super::nm::{self, Network as Wifi, State as Link};
    use super::super::tailscale::{self, Machine};
    use super::super::tests::{network, panel, press, spot};
    use super::*;
    use crate::testing::with_pen;
    use crate::widgets::{Pressed, Widget};

    fn seen(net: Net, vpns: Option<Vpns>) -> Seen {
        Seen { net, vpns }
    }

    /// What a press at `at` on the panel of `w` is on, as it shows now.
    fn on(w: &Network, at: Point) -> Option<Hit> {
        let now = seen(nm::net()?.ok()?, vpn::vpns());
        let (x, y) = w.local(at, Point::new(0.0, 0.0));
        w.hit(&now, x, y)
    }

    /// The samples with more networks, countries and machines than their
    /// pages have room for.
    fn crowded() {
        let mut n = nm::sample();
        n.networks = (0..20)
            .map(|i| Wifi {
                ssid: format!("Network {i}"),
                signal: 50,
                secured: false,
                in_use: false,
            })
            .collect();
        read(n);
        let mut v = vpn::tests::with_countries(30);
        let t = v.tailscale.as_mut().unwrap();
        let machine = t.machines[0].clone();
        t.machines = (0..20)
            .map(|i| Machine {
                name: format!("machine-{i}"),
                ..machine.clone()
            })
            .collect();
        vpn::tests::read(v);
    }

    #[test]
    fn a_tile_opens_its_page_and_changes_nothing_else() {
        read(nm::sample());
        vpn::tests::read(vpn::sample());
        let w = network();
        assert_eq!(page(), Page::Vpn, "the VPN's before any");
        assert!(super::super::key(engine::Key::Char('d')));
        for p in [Page::Connection, Page::Tailscale, Page::Vpn] {
            assert_eq!(press(&w, Hit::Tile(p)), Pressed::Redraw);
            assert_eq!(page(), p);
            assert!(w.turns(), "{p:?} slides in");
        }
        w.turned.set(None);
        press(&w, Hit::Tile(Page::Vpn));
        assert!(!w.turns(), "the page open stays");
        assert!(nm::tests::acted().is_empty());
        assert!(vpn::tests::acted().is_empty());
        assert!(tailscale::tests::acted().is_empty());
        assert_eq!(vpn::tests::typed(), "d", "what was typed stays");
        press(&w, Hit::Tile(Page::Tailscale));
        w.panel_closed();
        assert_eq!(page(), Page::Tailscale, "the next time it opens too");
    }

    #[test]
    fn each_tile_says_its_state_and_is_lit_while_up() {
        let says = |s: &Seen, page| {
            let (_, word, state, up) = tile_of(s, page);
            (word, state, up)
        };
        let words = |word, state: &str, up| (word, state.to_owned(), up);
        let s = seen(nm::sample(), Some(vpn::sample()));
        let wired = words("Wired", "Wired connection 1", true);
        assert_eq!(says(&s, Page::Connection), wired);
        assert_eq!(says(&s, Page::Vpn), words("VPN", "Germany", true));
        let on = words("Tailscale", "3 of 4 on", true);
        assert_eq!(says(&s, Page::Tailscale), on);
        let wifi = seen(on_wifi(60), None);
        let home = words("Wi-Fi", "Home", true);
        assert_eq!(says(&wifi, Page::Connection), home);
        let mut n = nm::sample();
        n.devices[0].state = Link::Disconnected;
        let offline = words("Offline", "no connection", false);
        assert_eq!(says(&seen(n, None), Page::Connection), offline);
        let unread = seen(nm::sample(), None);
        assert_eq!(says(&unread, Page::Vpn), words("VPN", "…", false));
        assert_eq!(
            says(&unread, Page::Tailscale),
            words("Tailscale", "…", false)
        );
        let mut v = vpn::sample();
        v.profiles[0].state = State::Down;
        (v.tailscale.as_mut().unwrap()).state = State::Down;
        let off = seen(nm::sample(), Some(v.clone()));
        assert_eq!(says(&off, Page::Vpn), words("VPN", "off", false));
        assert_eq!(
            says(&off, Page::Tailscale),
            words("Tailscale", "off", false)
        );
        v.pending = Some("CH#310".into());
        let going = seen(nm::sample(), Some(v.clone()));
        assert_eq!(says(&going, Page::Vpn), words("VPN", "connecting…", false));
        let bare = Vpns {
            profiles: Vec::new(),
            library: false,
            pending: None,
            tailscale: None,
            ..v
        };
        let bare = seen(nm::sample(), Some(bare));
        assert_eq!(says(&bare, Page::Vpn), words("VPN", "set up", false));
        let none = words("Tailscale", "not installed", false);
        assert_eq!(says(&bare, Page::Tailscale), none);
    }

    /// The card is one height, whichever page is open, and each page fills
    /// it to the same foot, its list cut there however long it is.
    #[test]
    fn the_pages_are_one_height() {
        crowded();
        let w = network();
        let size = w.panel_size();
        assert_eq!(size.1, w.g(HEIGHT));
        for p in Page::ALL {
            press(&w, Hit::Tile(p));
            w.turned.set(None);
            assert_eq!(w.panel_size(), size, "{p:?}");
            let lowest = with_pen(|pen| {
                let mut scene = Scene::new();
                w.draw_panel(&mut scene, panel(&w), 1.0, None, pen);
                (scene.shapes.iter())
                    .map(|s| s.bounds())
                    .filter(|[p0, p1]| p0.y <= p1.y)
                    .map(|[_, p1]| p1.y)
                    .fold(0.0, f32::max)
            });
            let foot = w.g(BOTTOM);
            assert!((lowest - foot).abs() < 1.0, "{p:?}: {lowest} for {foot}");
        }
        vpn::tests::read(Vpns::default());
        assert_eq!(w.panel_size(), size, "with nothing but the network");
    }

    #[test]
    fn each_page_scrolls_its_own_list() {
        crowded();
        let w = network();
        let card = panel(&w);
        press(&w, Hit::Tile(Page::Connection));
        let networks = spot(&w, Hit::Connection(connection::Hit::Join(0))).unwrap();
        assert!(w.scroll_panel(networks, card, 2.0));
        let third = Hit::Connection(connection::Hit::Join(2));
        assert_eq!(on(&w, networks), Some(third));
        press(&w, Hit::Tile(Page::Vpn));
        let fastest = Hit::Vpn(vpn::Hit::Fastest);
        let countries = spot(&w, fastest).expect("the VPN's list at its top");
        // Past Fastest and the heading over the other VPNs.
        assert!(w.scroll_panel(countries, card, 2.0));
        let office = Hit::Vpn(vpn::Hit::Profile(1));
        assert_eq!(on(&w, countries), Some(office));
        press(&w, Hit::Tile(Page::Tailscale));
        assert!(w.scroll_panel(countries, card, 1.0), "the machines");
        assert!(w.scroll_panel(countries, card, -5.0));
        assert!(!w.scroll_panel(countries, card, -1.0), "at the top");
        press(&w, Hit::Tile(Page::Connection));
        assert_eq!(on(&w, networks), Some(third), "kept");
        press(&w, Hit::Tile(Page::Vpn));
        assert_eq!(on(&w, countries), Some(office), "kept");
        w.panel_closed();
        let top = Hit::Vpn(vpn::Hit::Fastest);
        assert_eq!(on(&w, countries), Some(top), "from the top as it opens");
        let mut n = nm::sample();
        n.networks.truncate(1);
        read(n);
        press(&w, Hit::Tile(Page::Connection));
        assert!(!w.scroll_panel(networks, card, 1.0), "one network fits");
    }

    #[test]
    fn the_route_names_the_interface_the_server_and_the_internet() {
        let s = seen(nm::sample(), Some(vpn::sample()));
        assert_eq!(route(&s), "eno2 → DE#775 → internet");
        let mut own = vpn::sample();
        own.profiles[0].server = None;
        let own = seen(nm::sample(), Some(own));
        assert_eq!(route(&own), "eno2 → ProtonVPN DE#775 → internet");
    }

    #[test]
    fn without_a_vpn_the_route_is_the_interface_and_the_internet() {
        let mut off = vpn::sample();
        off.profiles[0].state = State::Down;
        let wired = seen(nm::sample(), Some(off.clone()));
        assert_eq!(route(&wired), "eno2 → internet");
        assert_eq!(route(&seen(on_wifi(60), Some(off))), "wlan0 → internet");
        let unread = seen(nm::sample(), None);
        assert_eq!(route(&unread), "eno2 → internet", "before it is read");
        let aside = Vpns {
            route: "eno2".into(),
            ..vpn::sample()
        };
        let aside = seen(nm::sample(), Some(aside));
        assert_eq!(route(&aside), "eno2 → internet", "up, but carrying none");
    }

    #[test]
    fn an_exit_node_stands_in_the_route() {
        let mut v = vpn::sample();
        v.profiles.clear();
        v.route = "tailscale0".into();
        (v.tailscale.as_mut().unwrap()).machines[0].exit = true;
        let exit = seen(nm::sample(), Some(v));
        assert_eq!(route(&exit), "eno2 → laptop → internet");
    }

    /// Wi-Fi's in dBm where the kernel's are read, or else as
    /// NetworkManager's share, over the network's name; a wired link's
    /// speed over its interface's; and offline, none.
    #[test]
    fn the_network_s_band_shows_wi_fi_s_signal_in_dbm_and_a_wired_link_s_speed() {
        let signal = |n: &Net| {
            let [signal, _] = figures(n, None);
            signal
        };
        let words = |name, figure: &str, under: &str| (name, figure.to_owned(), under.to_owned());
        let mut wired = nm::sample();
        assert_eq!(signal(&wired), words("Link", "1 Gb/s", "eno2"));
        wired.devices[0].speed = None;
        assert_eq!(signal(&wired), words("Link", "–", "eno2"));
        let mut wifi = on_wifi(60);
        assert_eq!(signal(&wifi), words("Signal", "60%", "Home"));
        wifi.dbm = Some(-56);
        assert_eq!(signal(&wifi), words("Signal", "-56 dBm", "Home"));
        let mut offline = nm::sample();
        offline.devices[0].state = Link::Disconnected;
        assert_eq!(signal(&offline), words("Signal", "–", "no connection"));
    }

    /// The network starts no ping of its own: it shows the traffic's, which
    /// pings only while a bar holds the traffic with `net.ping` on.
    #[test]
    fn the_ping_is_the_traffic_s_or_says_it_is_off() {
        let ping = |ping| {
            let [_, ping] = figures(&nm::sample(), ping);
            ping
        };
        let words = |figure: &str, under: &str| ("Ping", figure.to_owned(), under.to_owned());
        let answered = Some(("12 ms".to_owned(), "good"));
        assert_eq!(ping(answered), words("12 ms", "good"));
        let traffic = crate::widgets::net::ping();
        assert_eq!(traffic, None, "no bar holds the traffic");
        assert_eq!(ping(traffic), words("–", "the traffic's ping is off"));
    }

    /// Where it needs them, the rest cut short on the second.
    #[test]
    fn the_route_takes_two_lines_under_the_title() {
        read(nm::sample());
        let mut v = vpn::sample();
        v.profiles[0].server = None;
        vpn::tests::read(v);
        let w = network();
        let now = seen(nm::net().unwrap().unwrap(), vpn::vpns());
        let route = route(&now);
        assert_eq!(route, "eno2 → ProtonVPN DE#775 → internet");
        let (said, lines) = with_pen(|pen| {
            let mut scene = Scene::new();
            w.draw_panel(&mut scene, panel(&w), 1.0, None, pen);
            (
                sheet::says(&scene, pen, &route),
                sheet::subtitle(&scene).len(),
            )
        });
        assert!(said);
        assert_eq!(lines, 2);
    }

    /// The band alone, with nothing under it.
    #[test]
    fn without_networkmanager_the_band_says_why() {
        let w = network();
        for (failed, why) in [
            (None, "Looking for NetworkManager…"),
            (
                Some("cannot run nmcli: No such file or directory (os error 2)"),
                "nmcli is missing",
            ),
            (
                Some("Error: NetworkManager is not running."),
                "No NetworkManager",
            ),
        ] {
            if let Some(e) = failed {
                nm::tests::failed(e);
            }
            sheet::assert_band_alone(&w, why);
        }
    }

    #[test]
    fn offline_says_so() {
        let mut n = nm::sample();
        n.devices[0].state = Link::Disconnected;
        assert_eq!(route(&seen(n, Some(vpn::sample()))), "Offline");
    }
}
