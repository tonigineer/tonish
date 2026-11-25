//! The network's VPN page: a switch for the VPN, the one up, the other VPNs
//! NetworkManager keeps, and Proton's countries, which scroll, a click
//! joining the fastest server of one, and typing finding one; while nothing
//! is typed, the fastest server and the countries used most lately lead
//! them. Its reader, of NetworkManager's VPNs and Tailscale, is in
//! `link.rs`, Proton's servers are in `proton.rs` and the countries used in
//! `used.rs`.

mod link;
mod proton;
mod used;

use std::sync::Mutex;

use renderer::Point;

pub(super) use link::{Profile, State, Vpns, act, changed, follow, followed, sample, vpns};
use proton::Country;

use super::panel::{BOTTOM, FIELD, List, TILE_FOOT, TITLE, TOP, draw_group};
use crate::icons::symbols::Symbol;
use crate::sync::lock;
use crate::widgets::Align;
use crate::widgets::lines::{self, Line, ROW};
use crate::widgets::sheet::{PAD, SPACE, Sheet};

/// Where to get a connection to Proton, without one, and its lines' height.
const HELP: [&str; 3] = [
    "No connection to Proton yet.",
    "Download a WireGuard file at account.protonvpn.com,",
    "Downloads › WireGuard: it shows here to import.",
];
const HELP_LINE: f32 = 18.0;
/// The heading over a group of the countries, at the shipped size.
const GROUP: f32 = 24.0;

/// What was typed to find a country, and how far the list is scrolled, at
/// the shipped size: the shell hands the keys to [`key`], which has no
/// widget.
static TYPED: Mutex<String> = Mutex::new(String::new());
static SCROLL: Mutex<f32> = Mutex::new(0.0);

#[derive(Clone, Copy, Debug, PartialEq)]
pub(in super::super) enum Hit {
    Switch,
    Profile(usize),
    Search,
    Fastest,
    /// A country used lately, by its place in the Recent group.
    Recent(usize),
    Country(usize),
    /// A Proton WireGuard file in the downloads, to import.
    Import(usize),
    /// A heading over a group of the countries, which a press does
    /// nothing on.
    Heading(&'static str),
}

/// Where the page's tiles and rows are down the panel, at the shipped size.
struct Layout {
    current: (f32, f32),
    rows: Vec<(Hit, f32, f32)>,
    /// Proton's tile's top, and the countries.
    proton: Option<(f32, Option<List<Hit>>)>,
}

impl Vpns {
    /// Whether the switch has a way to connect: Proton's library, or a
    /// connection NetworkManager keeps.
    pub fn connects(&self) -> bool {
        self.library || !self.profiles.is_empty() || !self.files.is_empty()
    }
}

/// What the bar and the VPN's tile show of `v`: a shield checked while it
/// carries the traffic, struck through while no VPN is up.
pub(super) fn symbol(v: &Vpns) -> Symbol {
    match v.active() {
        Some(_) if v.carries() => Symbol::Guarded,
        Some(_) => Symbol::Shield,
        None => Symbol::Unguarded,
    }
}

/// Where Proton's server `name` is, as "Frankfurt, Germany", and how busy.
pub(super) fn place(v: &Vpns, name: &str) -> Option<(String, u8)> {
    let p = v.proton.as_deref()?;
    let (city, code, load) = p.places.get(name)?;
    let country = p.country(code).map_or(code.as_str(), |c| c.name.as_str());
    let place = if city.is_empty() {
        country.to_owned()
    } else {
        format!("{city}, {country}")
    };
    Some((place, *load))
}

/// The country Proton's server `name` is in, by its name, as "Germany".
pub(super) fn country(v: &Vpns, name: &str) -> Option<String> {
    let p = v.proton.as_deref()?;
    let (_, code, _) = p.places.get(name)?;
    Some(
        p.country(code)
            .map_or_else(|| code.clone(), |c| c.name.clone()),
    )
}

/// The two letters of the country Proton's server carrying the traffic is
/// in, such as "DE", while one does.
pub(super) fn country_code(v: &Vpns) -> Option<&str> {
    let p = v.active().filter(|_| v.carries())?;
    let (_, code, _) = v.proton.as_deref()?.places.get(p.proton()?)?;
    Some(code)
}

/// What refused the last change said, where it was not Tailscale's.
fn failed(v: &Vpns) -> Option<String> {
    (v.failed.as_ref())
        .filter(|(what, _)| what != super::tailscale::NAME)
        .map(|(_, e)| e.clone())
}

/// The countries the typed text finds, in name or code, and whether the
/// fastest server and the countries used lately lead them, as they do
/// while nothing is typed.
fn found(v: &Vpns) -> (bool, Vec<&Country>) {
    let typed = lock(&TYPED).to_lowercase();
    let Some(p) = v.proton.as_deref() else {
        return (false, Vec::new());
    };
    let countries = (p.countries.iter())
        .filter(|c| {
            typed.is_empty()
                || c.name.to_lowercase().contains(&typed)
                || c.code.to_lowercase() == typed
        })
        .collect();
    (typed.is_empty(), countries)
}

/// The countries used most lately, while nothing is typed.
fn recent(v: &Vpns) -> Vec<&Country> {
    match v.proton.as_deref() {
        Some(p) if lock(&TYPED).is_empty() => used::recent(p, used::now()),
        _ => Vec::new(),
    }
}

/// The countries' list's rows, each with its height: the fastest server,
/// then the countries used lately under a heading of their own, then every
/// country, or those the typed text finds.
fn entries(v: &Vpns) -> Vec<(Hit, f32)> {
    let (leads, countries) = found(v);
    let recent = recent(v);
    let mut rows = Vec::new();
    let fastest = v.proton.as_ref().is_some_and(|p| p.fastest.is_some());
    if leads && fastest {
        rows.push((Hit::Fastest, ROW));
    }
    if !recent.is_empty() {
        rows.push((Hit::Heading("Recent"), GROUP));
        rows.extend((0..recent.len()).map(|i| (Hit::Recent(i), ROW)));
        rows.push((Hit::Heading("All countries"), GROUP));
    }
    rows.extend((0..countries.len()).map(|i| (Hit::Country(i), ROW)));
    rows
}

fn layout(v: &Vpns) -> Layout {
    let mut rows = vec![(Hit::Switch, TOP, TITLE)];
    let mut y = TOP + TITLE + ROW;
    for i in (0..v.profiles.len()).filter(|&i| v.profiles[i].proton().is_none()) {
        rows.push((Hit::Profile(i), y, ROW));
        y += ROW;
    }
    y += TILE_FOOT;
    let current = (TOP, y);
    let proton = v.proton.as_ref().map(|_| {
        let top = y + SPACE;
        let y = top + TITLE;
        if v.proton_profile().is_some() || v.library {
            rows.push((Hit::Search, y, FIELD));
            let list = List::new(y + FIELD, BOTTOM - TILE_FOOT, entries(v));
            return (top, Some(list));
        }
        for i in 0..v.files.len() {
            rows.push((Hit::Import(i), y + i as f32 * ROW, ROW));
        }
        (top, None)
    });
    Layout {
        current,
        rows,
        proton,
    }
}

/// What `y` down the panel is on, at the shipped size.
pub(in super::super) fn hit(v: &Vpns, y: f32) -> Option<Hit> {
    let l = layout(v);
    if let Some((_, Some(list))) = &l.proton
        && let Some(hit) = list.at(y, *lock(&SCROLL))
    {
        return (!matches!(hit, Hit::Heading(_))).then_some(hit);
    }
    (l.rows.into_iter())
        .find(|&(_, top, h)| y >= top && y < top + h)
        .map(|(hit, ..)| hit)
}

pub(in super::super) fn draw(s: &mut Sheet, v: Option<&Vpns>, lit: Option<Hit>) {
    let accent = s.pen.theme.primary;
    let (left, right) = (s.left(), s.right());
    let Some(v) = v else {
        s.tile(left, right, TOP, TOP + TITLE + ROW + TILE_FOOT);
        s.tile_title(left, right, TOP, "Connection", "");
        lines::draw_empty(s, TOP + TITLE, "Looking for the VPNs…");
        return;
    };
    let l = layout(v);
    let (top, bottom) = l.current;
    s.tile(left, right, top, bottom);
    s.tile_title(left, right, top, "Connection", "");
    let active = v.active();
    let on = active.is_some() || v.pending.is_some();
    lines::draw_switch(s, top, on, lit == Some(Hit::Switch));
    draw_current(s, v, top + TITLE);
    for &(hit, top, h) in &l.rows {
        if let Hit::Profile(i) = hit {
            let p = &v.profiles[i];
            let kind = if p.wireguard { "WireGuard" } else { "VPN" };
            let detail = match p.state {
                State::Up => format!("{kind} · {}", p.device),
                State::Going => format!("{kind} · connecting"),
                State::Down => kind.to_owned(),
            };
            let figure = match p.state {
                State::Up => "up",
                State::Going => "…",
                State::Down => "connect",
            };
            let line = Line {
                picture: Symbol::Shield,
                on: p.state == State::Up,
                name: &p.name,
                detail: &detail,
                figure,
            };
            lines::draw(s, top, h, &line, accent, lit == Some(hit));
        }
    }
    let Some((top, list)) = &l.proton else {
        return;
    };
    let p = v.proton.as_deref().expect("laid out for Proton's list");
    s.tile(left, right, *top, BOTTOM);
    let note = format!("{} countries", p.countries.len());
    s.tile_title(left, right, *top, "Proton VPN", &note);
    let Some(list) = list else {
        // No connection to Proton yet: its WireGuard files in the
        // downloads, to import, or where to get one.
        if v.files.is_empty() {
            let size = s.g(10.5);
            for (i, text) in HELP.iter().enumerate() {
                let middle = s.p0.y + s.g(top + TITLE + 4.0 + (i as f32 + 0.5) * HELP_LINE);
                let at = Point::new(left + s.g(PAD), middle - s.pen.capitals(0.0, size));
                let ink = s.ink(if i == 0 { 0.75 } else { 0.45 });
                s.pen.write(s.scene, text, at, Align::Start, size, ink);
            }
        }
        for &(hit, top, h) in &l.rows {
            let Hit::Import(i) = hit else {
                continue;
            };
            let f = &v.files[i];
            let detail = match place(v, &f.server) {
                Some((place, _)) => format!("{} · {place}", f.server),
                None => f.server.clone(),
            };
            let line = Line {
                picture: Symbol::Shield,
                on: false,
                name: &f.name,
                detail: &detail,
                figure: "import",
            };
            lines::draw(s, top, h, &line, accent, lit == Some(hit));
        }
        return;
    };
    let typed = lock(&TYPED).clone();
    let hint = "Type to find a country";
    let search = list.top - FIELD;
    s.field(
        search,
        FIELD,
        Symbol::Search,
        &typed,
        hint,
        lit == Some(Hit::Search),
    );
    let (_, countries) = found(v);
    let recent = recent(v);
    let in_use = active
        .and_then(Profile::proton)
        .and_then(|name| p.places.get(name))
        .map(|(_, code, _)| code.as_str());
    list.draw(s, *lock(&SCROLL), |s, hit, top, h| {
        let is_lit = lit == Some(hit);
        match hit {
            Hit::Fastest => {
                let Some(f) = &p.fastest else {
                    return;
                };
                let country = p
                    .country(&f.country)
                    .map_or(f.country.as_str(), |c| &c.name);
                let detail = format!("{country} · {} · {}", f.name, f.city);
                let figure = format!("{}%", f.load);
                let line = Line {
                    picture: Symbol::Bolt,
                    on: false,
                    name: "Fastest",
                    detail: &detail,
                    figure: &figure,
                };
                lines::draw(s, top, h, &line, accent, is_lit);
            }
            Hit::Heading(name) => draw_group(s, top, h, name),
            Hit::Recent(i) => {
                let c = recent[i];
                draw_country(s, top, c, in_use == Some(&c.code), is_lit);
            }
            Hit::Country(i) => {
                let c = countries[i];
                draw_country(s, top, c, in_use == Some(&c.code), is_lit);
            }
            _ => {}
        }
    });
    if countries.is_empty() {
        lines::draw_empty(s, list.top, "No country by that name");
    }
}

/// The VPN up, or connecting, or that none is, on its row from `top`.
fn draw_current(s: &mut Sheet, v: &Vpns, top: f32) {
    let accent = s.pen.theme.primary;
    let Some(p) = v.active() else {
        let detail = failed(v).unwrap_or_else(|| {
            if v.route.is_empty() {
                "Offline".into()
            } else {
                format!("The traffic goes out through {}", v.route)
            }
        });
        let pending = v
            .pending
            .as_deref()
            .filter(|&p| p != super::tailscale::NAME);
        let line = Line {
            picture: Symbol::Unguarded,
            on: false,
            name: pending.unwrap_or("Not connected"),
            detail: &detail,
            figure: if pending.is_some() {
                "connecting"
            } else {
                "off"
            },
        };
        lines::draw(s, top, ROW, &line, accent, false);
        return;
    };
    let shown = p.proton().unwrap_or(&p.name);
    let (name, detail) = match place(v, shown) {
        Some((place, load)) => (
            format!("{shown} · {place}"),
            format!("Proton · WireGuard · load {load}%"),
        ),
        None => {
            let kind = if p.wireguard { "WireGuard" } else { "VPN" };
            (shown.to_owned(), format!("{kind} · {}", p.device))
        }
    };
    let detail = failed(v).unwrap_or(detail);
    let figure = match p.state {
        State::Going => "connecting",
        State::Up if p.device == v.route => "in use",
        State::Up => "up",
        State::Down => "down",
    };
    let line = Line {
        picture: symbol(v),
        on: v.carries(),
        name: &name,
        detail: &detail,
        figure,
    };
    lines::draw(s, top, ROW, &line, accent, false);
}

/// A country's row: its code on the button, where the others have a
/// picture, its name over its best server, and how busy that is.
fn draw_country(s: &mut Sheet, top: f32, c: &Country, on: bool, lit: bool) {
    let accent = s.pen.theme.primary;
    let detail = format!("{} · {} · {} servers", c.best.name, c.best.city, c.servers);
    let figure = format!("{}%", c.best.load);
    let line = Line {
        picture: Symbol::Shield,
        on,
        name: &c.name,
        detail: &detail,
        figure: &figure,
    };
    lines::draw_badged(s, top, ROW, &line, accent, lit, Some(&c.code));
}

pub(in super::super) fn press(v: &Vpns, hit: Hit) {
    match hit {
        Hit::Switch => match (v.active(), v.proton_profile(), v.files.first()) {
            (Some(p), ..) if p.proton().is_some() && v.library => {
                link::proton_disconnect(&p.name);
            }
            (Some(p), ..) => link::down(p),
            (None, ..) if v.library => link::proton_connect("fastest"),
            (None, Some(p), _) => link::up(p),
            (None, None, Some(f)) => link::import(f),
            (None, None, None) => {
                if let Some(p) = v.profiles.first() {
                    link::up(p);
                }
            }
        },
        Hit::Import(i) => {
            if let Some(f) = v.files.get(i) {
                link::import(f);
            }
        }
        Hit::Profile(i) => {
            let p = &v.profiles[i];
            if p.state == State::Down {
                link::up(p);
            } else {
                link::down(p);
            }
        }
        Hit::Fastest => {
            if let Some(s) = v.proton.as_ref().and_then(|p| p.fastest.clone()) {
                link::join(v, &s);
            }
        }
        Hit::Recent(i) => {
            if let Some(c) = recent(v).get(i) {
                link::join(v, &c.best.clone());
            }
        }
        Hit::Country(i) => {
            if let Some(c) = found(v).1.get(i) {
                link::join(v, &c.best.clone());
            }
        }
        Hit::Search => {
            lock(&TYPED).clear();
            *lock(&SCROLL) = 0.0;
        }
        Hit::Heading(_) => {}
    }
}

/// The countries, a row for each of the wheel's `steps`.
pub(in super::super) fn scroll(v: &Vpns, steps: f32) -> bool {
    match layout(v).proton {
        Some((_, Some(list))) => list.scroll(&SCROLL, steps),
        _ => false,
    }
}

/// Keys typed while the page is open, which find a country; Enter joins
/// the first found, and Escape empties what was typed before it closes the
/// panel.
pub(in super::super) fn key(key: engine::Key) -> bool {
    use engine::Key;
    let mut typed = lock(&TYPED);
    match key {
        Key::Char(c) if !c.is_control() => typed.push(c),
        Key::Backspace if !typed.is_empty() => {
            typed.pop();
        }
        Key::Escape if !typed.is_empty() => typed.clear(),
        Key::Enter => {
            drop(typed);
            if let Some(v) = link::vpns() {
                let (leads, countries) = found(&v);
                let fastest = v.proton.as_ref().and_then(|p| p.fastest.clone());
                let server = match countries.first() {
                    _ if leads && fastest.is_some() => fastest,
                    Some(c) => Some(c.best.clone()),
                    None => None,
                };
                if let Some(s) = server {
                    link::join(&v, &s);
                }
            }
            return true;
        }
        _ => return false,
    }
    drop(typed);
    *lock(&SCROLL) = 0.0;
    link::tell();
    true
}

/// The panel opens: a file downloaded since, or a change NetworkManager has
/// not told of, shows.
pub(in super::super) fn opened() {
    link::ask();
}

/// The panel closed: what was typed and the scroll go.
pub(in super::super) fn closed() {
    lock(&TYPED).clear();
    *lock(&SCROLL) = 0.0;
}

#[cfg(test)]
pub(super) mod tests {
    use std::sync::Arc;

    use engine::Key;

    pub(in super::super) use super::link::tests::{acted, read};
    use super::used::tests::{kept, used};
    use super::*;

    /// What was typed to find a country.
    pub(in super::super) fn typed() -> String {
        lock(&TYPED).clone()
    }

    /// The sample, with `count` countries in Proton's list, more than the
    /// page has room for.
    pub(in super::super) fn with_countries(count: usize) -> Vpns {
        let mut v = sample();
        let p = Arc::make_mut(v.proton.as_mut().expect("the sample has Proton's list"));
        let best = p.countries[0].best.clone();
        p.countries = (0..count)
            .map(|i| Country {
                code: format!("C{i}"),
                name: format!("Country {i:02}"),
                best: best.clone(),
                servers: 1,
            })
            .collect();
        v
    }

    fn rows(v: &Vpns) -> Vec<Hit> {
        entries(v).into_iter().map(|(hit, _)| hit).collect()
    }

    #[test]
    fn typing_hides_recent_as_it_hides_fastest() {
        let v = sample();
        read(v.clone());
        kept(Vec::new());
        let all = (0..4).map(Hit::Country);
        let plain: Vec<Hit> = std::iter::once(Hit::Fastest).chain(all.clone()).collect();
        assert_eq!(rows(&v), plain, "without a country used, no Recent");
        kept(vec![used("DE", 2, 1)]);
        let mut grouped = vec![
            Hit::Fastest,
            Hit::Heading("Recent"),
            Hit::Recent(0),
            Hit::Heading("All countries"),
        ];
        grouped.extend(all);
        assert_eq!(rows(&v), grouped);
        for c in "ger".chars() {
            assert!(key(Key::Char(c)));
        }
        assert_eq!(rows(&v), [Hit::Country(0)], "Germany alone");
        assert!(key(Key::Escape));
        assert_eq!(rows(&v), grouped);
    }

    #[test]
    fn a_click_on_a_country_or_enter_joins_its_best_server() {
        let v = sample();
        read(v.clone());
        kept(vec![used("NL", 1, 0)]);
        press(&v, Hit::Country(0));
        press(&v, Hit::Fastest);
        press(&v, Hit::Recent(0));
        assert_eq!(acted(), ["AT#60", "DE#775", "NL#212"]);
        assert!(key(Key::Enter));
        assert_eq!(acted(), ["DE#775"], "with nothing typed, the fastest");
        for c in "swi".chars() {
            key(Key::Char(c));
        }
        assert!(key(Key::Enter));
        assert_eq!(acted(), ["CH#310"]);
        press(&v, Hit::Search);
        assert_eq!(typed(), "", "a press on the field empties it");
    }

    #[test]
    fn the_switch_brings_the_vpn_down_or_up_the_fastest() {
        let v = sample();
        press(&v, Hit::Switch);
        assert_eq!(acted(), ["ProtonVPN DE#775"]);
        let mut off = sample();
        off.profiles[0].state = State::Down;
        press(&off, Hit::Switch);
        assert_eq!(acted(), ["fastest"], "with Proton's library");
        off.library = false;
        press(&off, Hit::Switch);
        assert_eq!(acted(), ["ProtonVPN DE#775"], "through its connection");
        assert!(off.connects());
        let none = Vpns {
            profiles: Vec::new(),
            ..off
        };
        assert!(!none.connects(), "nothing to connect with");
    }
}
