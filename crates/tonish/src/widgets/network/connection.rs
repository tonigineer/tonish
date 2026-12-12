//! The network's Connection page: the wired and wireless devices, which a
//! click brings up or down, and where there is a Wi-Fi card, its radio and
//! the networks in reach, which scroll, and which a click joins, or for a
//! secured one NetworkManager keeps no password for, asks the password of
//! under its row.
//!
//! A VPN's device, Tailscale's among them, is no connection here: the VPN
//! and Tailscale have tiles and pages of their own.

use std::sync::Mutex;

use super::nm::{self, Kind, Net, State};
use super::panel::{BOTTOM, FIELD, List, TILE_FOOT, TITLE, TOP};
use crate::clipboard::{self, To};
use crate::icons::symbols::Symbol;
use crate::sync::lock;
use crate::typing::{Keyed, Typing};
use crate::units;
use crate::widgets::lines::{self, Line, ROW};
use crate::widgets::sheet::{SPACE, Sheet};

/// The network whose password is asked for, and what was typed, and how
/// far the networks are scrolled, at the shipped size: the shell hands the
/// keys to [`key`], which has no widget.
static ASKING: Mutex<Option<Asking>> = Mutex::new(None);
static SCROLL: Mutex<f32> = Mutex::new(0.0);

struct Asking {
    ssid: String,
    typing: Typing,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Hit {
    /// A device, by its place among the network's.
    Device(usize),
    Radio,
    Join(usize),
    Password,
}

/// Where the page's tiles and rows are down the panel, at the shipped size.
struct Layout {
    devices: (f32, f32),
    rows: Vec<(Hit, f32, f32)>,
    /// The Wi-Fi tile's top, and its networks.
    wifi: Option<(f32, List<Hit>)>,
}

/// The network whose password is asked for, while one is.
pub(super) fn asked() -> Option<String> {
    lock(&ASKING).as_ref().map(|a| a.ssid.clone())
}

/// The devices the page lists, by their place among the network's.
fn listed(n: &Net) -> impl Iterator<Item = usize> + '_ {
    (0..n.devices.len()).filter(|&i| n.devices[i].kind != Kind::Vpn)
}

fn layout(n: &Net) -> Layout {
    let mut rows = Vec::new();
    let mut y = TOP + TITLE;
    for i in listed(n) {
        rows.push((Hit::Device(i), y, ROW));
        y += ROW;
    }
    if rows.is_empty() {
        y += ROW;
    }
    y += TILE_FOOT;
    let devices = (TOP, y);
    let wifi = n.has_wifi().then(|| {
        let top = y + SPACE;
        rows.push((Hit::Radio, top, TITLE));
        let asking = asked();
        let networks = (n.networks.iter().enumerate()).flat_map(|(i, w)| {
            let field = (asking.as_ref() == Some(&w.ssid)).then_some((Hit::Password, FIELD));
            std::iter::once((Hit::Join(i), ROW)).chain(field)
        });
        let list = List::new(
            top + TITLE,
            BOTTOM - TILE_FOOT,
            networks.collect::<Vec<_>>(),
        );
        (top, list)
    });
    Layout {
        devices,
        rows,
        wifi,
    }
}

/// What `y` down the panel is on, at the shipped size.
pub(super) fn hit(n: &Net, y: f32) -> Option<Hit> {
    let l = layout(n);
    if let Some((_, list)) = &l.wifi
        && let Some(hit) = list.at(y, *lock(&SCROLL))
    {
        return Some(hit);
    }
    (l.rows.into_iter())
        .find(|&(_, top, h)| y >= top && y < top + h)
        .map(|(hit, ..)| hit)
}

pub(super) fn draw(s: &mut Sheet, n: &Net, lit: Option<Hit>) {
    let accent = s.pen.theme.primary;
    let (left, right) = (s.left(), s.right());
    let l = layout(n);
    let (top, bottom) = l.devices;
    s.tile(left, right, top, bottom);
    let up = (listed(n))
        .filter(|&i| n.devices[i].state == State::Connected)
        .count();
    s.tile_title(left, right, top, "Connections", &format!("{up} up"));
    if listed(n).next().is_none() {
        lines::draw_empty(s, top + TITLE, "No wired or wireless device");
    }
    for &(hit, top, h) in &l.rows {
        if let Hit::Device(i) = hit {
            draw_device(s, n, i, top, h, lit == Some(hit));
        }
    }
    let Some((top, list)) = &l.wifi else {
        return;
    };
    s.tile(left, right, *top, BOTTOM);
    s.tile_title(left, right, *top, "Wi-Fi", "");
    lines::draw_switch(s, *top, n.radio, lit == Some(Hit::Radio));
    if n.networks.is_empty() {
        let text = if n.radio {
            "No networks in reach"
        } else {
            "The radio is off"
        };
        lines::draw_empty(s, top + TITLE, text);
    }
    list.draw(s, *lock(&SCROLL), |s, hit, top, h| match hit {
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
                picture: Symbol::Wifi(super::arcs(w.signal)),
                on: w.in_use,
                name: &w.ssid,
                detail: failed.as_deref().unwrap_or(detail),
                figure: &figure,
            };
            lines::draw(s, top, h, &line, accent, lit == Some(hit));
        }
        Hit::Password => {
            // Dots, never the password, so that no one beside the screen
            // reads it.
            let typed = (lock(&ASKING).as_ref()).map_or_else(Typing::empty, |a| a.typing.clone());
            let dots = "•".repeat(typed.text.len());
            let hint = "Password, then Enter";
            s.field(
                top,
                h,
                Symbol::Lock,
                (&dots, &typed),
                hint,
                lit == Some(hit),
            );
        }
        Hit::Device(_) | Hit::Radio => {}
    });
}

fn draw_device(s: &mut Sheet, n: &Net, i: usize, top: f32, h: f32, lit: bool) {
    let accent = s.pen.theme.primary;
    let d = &n.devices[i];
    let picture = match d.kind {
        Kind::Wired => Symbol::Wired,
        Kind::Wifi if d.state == State::Unavailable => Symbol::Offline,
        Kind::Wifi => Symbol::Wifi(n.signal().map_or(3, super::arcs)),
        Kind::Vpn => Symbol::Shield,
    };
    let name = if d.connection.is_empty() {
        &d.name
    } else {
        &d.connection
    };
    let detail = match (d.state, d.address.is_empty()) {
        (State::Connected, false) => format!("{} · {}", d.name, d.address),
        (State::Connected, true) => d.name.clone(),
        (State::Connecting, _) => format!("{} · connecting", d.name),
        (State::Disconnected, _) => format!("{} · disconnected", d.name),
        (State::Unavailable, _) => format!("{} · unavailable", d.name),
    };
    let detail = nm::failed(&d.name).unwrap_or(detail);
    let figure = match (d.state, d.speed) {
        (State::Connected, Some(s)) => units::speed(s),
        (State::Connected, None) => "up".into(),
        _ => "down".into(),
    };
    let line = Line {
        picture,
        on: d.state == State::Connected,
        name,
        detail: &detail,
        figure: &figure,
    };
    lines::draw(s, top, h, &line, accent, lit);
}

pub(super) fn press(n: &Net, hit: Hit) {
    match hit {
        Hit::Device(i) => nm::toggle(&n.devices[i]),
        Hit::Radio => nm::radio(!n.radio),
        Hit::Join(i) => {
            let w = &n.networks[i];
            let mut asking = lock(&ASKING);
            let again = asking.as_ref().is_some_and(|a| a.ssid == w.ssid);
            *asking = None;
            if n.asks(w) && !again {
                *asking = Some(Asking {
                    ssid: w.ssid.clone(),
                    typing: Typing::empty(),
                });
            } else if !again {
                nm::join(&w.ssid);
            }
        }
        Hit::Password => {}
    }
}

/// The networks, a row for each of the wheel's `steps`.
pub(super) fn scroll(n: &Net, steps: f32) -> bool {
    (layout(n).wifi).is_some_and(|(_, list)| list.scroll(&SCROLL, steps))
}

/// Keys typed while the page asks for a password: Enter joins with it, and
/// Escape leaves the field, before a second closes the panel. Ctrl+C and
/// Ctrl+X copy nothing from it, as from any password's field.
pub(super) fn key(key: engine::Key) -> bool {
    use engine::Key;
    let mut asking = lock(&ASKING);
    let Some(a) = asking.as_mut() else {
        return false;
    };
    if matches!(key, Key::Ctrl('c' | 'x')) {
        return true;
    }
    match a.typing.key(key) {
        Keyed::Text | Keyed::Moved => {}
        Keyed::Paste => {
            clipboard::paste(To::Password);
            return true;
        }
        Keyed::Other => match key {
            Key::Escape => *asking = None,
            Key::Enter if a.typing.text.is_empty() => {}
            Key::Enter => {
                let a = asking.take().expect("asked for above");
                if let Some(Ok(n)) = nm::net()
                    && let Some(card) = n.wifi()
                {
                    nm::join_with(&a.ssid, &card.name, a.typing.text());
                }
            }
            _ => return false,
        },
    }
    drop(asking);
    nm::tell();
    true
}

/// `text` pasted into the password, where it is still asked for, as
/// though it were typed.
pub(super) fn paste(text: &str) {
    if let Some(a) = lock(&ASKING).as_mut() {
        a.typing.insert(text);
    }
    nm::tell();
}

/// The panel closed: the field and the scroll go.
pub(super) fn closed() {
    *lock(&ASKING) = None;
    *lock(&SCROLL) = 0.0;
}

#[cfg(test)]
pub(super) mod tests {
    use engine::Key;

    use super::super::nm::tests::{acted, read};
    use super::super::panel::{Hit as Panel, Page};
    use super::super::tests::{network, press, spot};
    use super::super::{tailscale, vpn};
    use super::*;
    use crate::widgets::Pressed;

    /// What was typed in the password's field, while it is open.
    pub(in super::super) fn typed() -> Option<String> {
        lock(&ASKING).as_ref().map(|a| a.typing.text())
    }

    /// The network's panel on the Connection page, showing `n`.
    fn on_page(n: &Net) -> super::super::Network {
        read(n.clone());
        let w = network();
        press(&w, Panel::Tile(Page::Connection));
        w
    }

    fn join(i: usize) -> Panel {
        Panel::Connection(Hit::Join(i))
    }

    #[test]
    fn a_secured_network_without_a_connection_asks_for_a_password() {
        // Two secured networks, of which NetworkManager keeps neither.
        let w = on_page(&nm::sample());
        assert_eq!(press(&w, join(0)), Pressed::Redraw);
        assert_eq!(asked().as_deref(), Some("Home"));
        assert!(spot(&w, Panel::Connection(Hit::Password)).is_some());
        assert!(key(Key::Char('x')) && key(Key::Escape));
        assert_eq!(asked(), None, "Escape leaves the field");
        press(&w, join(0));
        press(&w, join(0));
        assert_eq!(asked(), None, "and so does a second click");
        press(&w, join(0));
        for k in [
            Key::Char('h'),
            Key::Char('x'),
            Key::Backspace,
            Key::Char('i'),
        ] {
            assert!(key(k), "{k:?}");
        }
        assert_eq!(typed().as_deref(), Some("hi"));
        assert!(acted().is_empty(), "nothing joined until Enter");
        assert!(key(Key::Enter));
        assert_eq!(acted(), [["join", "Home", "wlan0"]]);
        assert_eq!(asked(), None);
        assert!(
            !key(Key::Char('x')),
            "without the field, a key goes elsewhere"
        );
    }

    /// Nor does Ctrl+X cut it, though Ctrl+A selects it, as in any
    /// password's field: the clipboard keeps what it held.
    #[test]
    fn ctrl_c_copies_nothing_from_the_password() {
        let w = on_page(&nm::sample());
        press(&w, join(0));
        for c in "secret".chars() {
            key(Key::Char(c));
        }
        crate::clipboard::stand_in("before");
        assert!(key(Key::Ctrl('c')));
        assert!(key(Key::Ctrl('a')));
        assert!(key(Key::Ctrl('x')));
        assert_eq!(crate::clipboard::held(), "before");
        assert_eq!(typed().as_deref(), Some("secret"));
        // Typing replaces what is selected.
        key(Key::Char('s'));
        assert_eq!(typed().as_deref(), Some("s"));
    }

    #[test]
    fn an_open_or_known_network_joins_at_once() {
        let mut n = nm::sample();
        n.networks[0].secured = false;
        n.known.push(n.networks[1].ssid.clone());
        let w = on_page(&n);
        for (i, ssid) in [(0, "Home"), (1, "Neighbours")] {
            assert_eq!(press(&w, join(i)), Pressed::Redraw);
            assert_eq!(asked(), None, "{ssid}");
            assert_eq!(acted(), [["device", "wifi", "connect", ssid]]);
        }
    }

    /// Tailscale's device is a tunnel NetworkManager lists, which its own
    /// tile and page show rather than the connections.
    #[test]
    fn tailscale0_is_on_the_tailscale_page_not_among_the_connections() {
        let n = nm::sample();
        assert_eq!(n.devices[2].name, "tailscale0");
        vpn::tests::read(vpn::sample());
        let w = on_page(&n);
        let device = |i| spot(&w, Panel::Connection(Hit::Device(i)));
        assert!(device(0).is_some() && device(1).is_some());
        assert_eq!(device(2), None);
        press(&w, Panel::Connection(Hit::Device(0)));
        assert_eq!(acted(), [["device", "disconnect", "eno2"]]);
        press(&w, Panel::Tile(Page::Tailscale));
        let switch = Panel::Tailscale(tailscale::Hit::Switch);
        assert!(spot(&w, switch).is_some());
    }
}
