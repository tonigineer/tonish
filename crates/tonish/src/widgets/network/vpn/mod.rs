//! The network's VPN page, one tile: a switch for the VPN on its title,
//! with where the VPN up goes beside it, and Proton's countries, which
//! scroll, a click joining the fastest server of one, and typing finding
//! one; while nothing is typed, the fastest server, the countries used most
//! lately and the other VPNs NetworkManager keeps lead them. Its reader, of
//! NetworkManager's VPNs and Tailscale, is in `link.rs`, Proton's servers
//! are in `proton.rs` and the countries used in `used.rs`.

mod link;
mod proton;
mod used;

use std::sync::Mutex;

use renderer::Point;

#[cfg(test)]
pub(super) use link::sample;
pub(super) use link::{Profile, State, Vpns, act, changed, follow, vpns};
use proton::Country;

use super::panel::{BOTTOM, FIELD, List, TILE_FOOT, TITLE, TOP, draw_group};
use crate::clipboard::{self, To};
use crate::icons::symbols::Symbol;
use crate::icons::{self, Icon};
use crate::sync::lock;
use crate::typing::{Keyed, Typing};
use crate::widgets::Align;
use crate::widgets::lines::{self, Badge, Line, ROW};
use crate::widgets::sheet::{PAD, Sheet};

/// Where to get a connection to Proton, without one, and its lines' height.
const HELP: [&str; 3] = [
    "No connection to Proton yet.",
    "Download a WireGuard file at account.protonvpn.com,",
    "Downloads › WireGuard: it shows here to import.",
];
const HELP_LINE: f32 = 18.0;
/// The heading over a group of the list's rows, at the shipped size.
const GROUP: f32 = 24.0;

/// What was typed to find a country, and how far the list is scrolled, at
/// the shipped size: the shell hands the keys to [`key`], which has no
/// widget.
static TYPED: Mutex<Typing> = Mutex::new(Typing::empty());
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
    /// A heading over a group of the list's rows, which a press does
    /// nothing on.
    Heading(&'static str),
}

/// Where the page's tile ends and its rows are down the panel, at the
/// shipped size.
struct Layout {
    bottom: f32,
    rows: Vec<(Hit, f32, f32)>,
    under: Under,
}

/// What the tile holds under its title.
enum Under {
    /// Proton's countries, under the search, with the other VPNs among
    /// them.
    Countries(List<Hit>),
    /// No connection to Proton yet, from this far down: its WireGuard files
    /// in the downloads, to import, or where to get one.
    Setup(f32),
    /// Without Proton's list, the other VPNs' rows alone.
    Others,
    /// No VPN at all, which a line says, where a tile of its title alone
    /// would not say why it holds nothing.
    Nothing,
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
    let (city, country, load) = located(v, name)?;
    let place = if city.is_empty() {
        country.to_owned()
    } else {
        format!("{city}, {country}")
    };
    Some((place, load))
}

/// The city Proton's server `name` is in, which may be unknown, the
/// country's name, and how busy the server is.
fn located<'a>(v: &'a Vpns, name: &str) -> Option<(&'a str, &'a str, u8)> {
    let p = v.proton.as_deref()?;
    let (city, code, load) = p.places.get(name)?;
    let country = p.country(code).map_or(code.as_str(), |c| c.name.as_str());
    Some((city, country, *load))
}

/// The country Proton's server `name` is in, by its name, as "Germany".
pub(super) fn country(v: &Vpns, name: &str) -> Option<String> {
    located(v, name).map(|(_, country, _)| country.to_owned())
}

/// What refused the last change said, where it was not Tailscale's.
fn failed(v: &Vpns) -> Option<String> {
    (v.failed.as_ref())
        .filter(|(what, _)| what != super::tailscale::NAME)
        .map(|(_, e)| e.clone())
}

/// What the tile's title says at its right: what refused the last change,
/// else the city the VPN up goes out in and how busy its server is, or
/// the VPN's name where it is no server in Proton's list, else how many
/// countries Proton offers.
///
/// A refusal comes first, though a VPN is still up after it, because a
/// country pressed that is refused would otherwise leave the city before
/// it on the title, as if the press had done nothing.
fn note(v: &Vpns) -> String {
    if let Some(e) = failed(v) {
        return e;
    }
    if let Some(p) = v.active() {
        let shown = p.proton().unwrap_or(&p.name);
        return match located(v, shown) {
            Some((city, country, load)) => {
                let city = if city.is_empty() { country } else { city };
                format!("{city} · load {load}%")
            }
            None => shown.to_owned(),
        };
    }
    (v.proton.as_deref())
        .map(|p| format!("Proton · {} countries", p.countries.len()))
        .unwrap_or_default()
}

/// The countries the typed text finds, in name or code, and whether the
/// fastest server, the countries used lately and the other VPNs lead them,
/// as they do while nothing is typed.
fn found(v: &Vpns) -> (bool, Vec<&Country>) {
    let typed = lock(&TYPED).text().to_lowercase();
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
        Some(p) if lock(&TYPED).text.is_empty() => used::recent(p, used::now()),
        _ => Vec::new(),
    }
}

/// The VPNs NetworkManager keeps other than the connection to Proton, by
/// their place among the profiles.
fn others(v: &Vpns) -> impl Iterator<Item = usize> + '_ {
    (0..v.profiles.len()).filter(|&i| v.profiles[i].proton().is_none())
}

/// The countries' list's rows, each with its height: the fastest server,
/// then the countries used lately and the other VPNs, each group under a
/// heading of its own, then every country, or those the typed text finds.
///
/// The other VPNs are rows of the list rather than of the tile above it,
/// where each would take a row from the countries' window however many
/// the user keeps, and typing hides them as it hides the fastest server.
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
    }
    let mut others = others(v).filter(|_| leads).peekable();
    if others.peek().is_some() {
        rows.push((Hit::Heading("Other VPNs"), GROUP));
        rows.extend(others.map(|i| (Hit::Profile(i), ROW)));
    }
    if rows.iter().any(|(hit, _)| matches!(hit, Hit::Heading(_))) {
        rows.push((Hit::Heading("All countries"), GROUP));
    }
    rows.extend((0..countries.len()).map(|i| (Hit::Country(i), ROW)));
    rows
}

fn layout(v: &Vpns) -> Layout {
    let mut rows = vec![(Hit::Switch, TOP, TITLE)];
    let mut y = TOP + TITLE;
    if v.proton.is_some() && (v.proton_profile().is_some() || v.library) {
        rows.push((Hit::Search, y, FIELD));
        let list = List::new(y + FIELD, BOTTOM - TILE_FOOT, entries(v));
        return Layout {
            bottom: BOTTOM,
            rows,
            under: Under::Countries(list),
        };
    }
    for i in others(v) {
        rows.push((Hit::Profile(i), y, ROW));
        y += ROW;
    }
    if v.proton.is_none() {
        let under = if v.connects() {
            Under::Others
        } else {
            y += ROW;
            Under::Nothing
        };
        return Layout {
            bottom: y + TILE_FOOT,
            rows,
            under,
        };
    }
    for i in 0..v.files.len() {
        rows.push((Hit::Import(i), y + i as f32 * ROW, ROW));
    }
    Layout {
        bottom: BOTTOM,
        rows,
        under: Under::Setup(y),
    }
}

/// What `y` down the panel is on, at the shipped size.
pub(in super::super) fn hit(v: &Vpns, y: f32) -> Option<Hit> {
    let l = layout(v);
    if let Under::Countries(list) = &l.under
        && let Some(hit) = list.at(y, *lock(&SCROLL))
    {
        return (!matches!(hit, Hit::Heading(_))).then_some(hit);
    }
    (l.rows.into_iter())
        .find(|&(_, top, h)| y >= top && y < top + h)
        .map(|(hit, ..)| hit)
}

pub(in super::super) fn draw(s: &mut Sheet, v: Option<&Vpns>, lit: Option<Hit>) {
    let (left, right) = (s.left(), s.right());
    let Some(v) = v else {
        s.tile(left, right, TOP, TOP + TITLE + ROW + TILE_FOOT);
        s.tile_title(left, right, TOP, "VPN", "");
        lines::draw_empty(s, TOP + TITLE, "Looking for the VPNs…");
        return;
    };
    let l = layout(v);
    s.tile(left, right, TOP, l.bottom);
    // The note ends short of the switch, which takes the title's right end.
    let [switch, _] = lines::switch_rect(s, TOP);
    s.tile_title(left, switch.x, TOP, "VPN", &note(v));
    let on = v.active().is_some() || v.pending.is_some();
    lines::draw_switch(s, TOP, on, lit == Some(Hit::Switch));
    for &(hit, top, h) in &l.rows {
        if let Hit::Profile(i) = hit {
            draw_profile(s, &v.profiles[i], top, h, lit == Some(hit));
        }
    }
    match &l.under {
        Under::Countries(list) => draw_countries(s, v, list, lit),
        Under::Setup(y) => draw_setup(s, v, &l.rows, *y, lit),
        Under::Others => {}
        Under::Nothing => lines::draw_empty(s, TOP + TITLE, "No VPN set up"),
    }
}

/// One of the other VPNs NetworkManager keeps, on its row from `top`.
fn draw_profile(s: &mut Sheet, p: &Profile, top: f32, h: f32, lit: bool) {
    let accent = s.pen.theme.primary;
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
    lines::draw(s, top, h, &line, accent, lit);
}

/// No connection to Proton yet, from `y` down: its WireGuard files in the
/// downloads, to import, on their `rows`, or where to get one.
fn draw_setup(s: &mut Sheet, v: &Vpns, rows: &[(Hit, f32, f32)], y: f32, lit: Option<Hit>) {
    let accent = s.pen.theme.primary;
    if v.files.is_empty() {
        let left = s.left();
        let size = s.g(10.5);
        for (i, text) in HELP.iter().enumerate() {
            let middle = s.p0.y + s.g(y + 4.0 + (i as f32 + 0.5) * HELP_LINE);
            let at = Point::new(left + s.g(PAD), middle - s.pen.capitals(0.0, size));
            let ink = s.ink(if i == 0 { 0.75 } else { 0.45 });
            s.pen.write(s.scene, text, at, Align::Start, size, ink);
        }
    }
    for &(hit, top, h) in rows {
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
}

/// The search, and under it the list of Proton's countries, which leads
/// with the fastest server, the countries used lately and the other VPNs
/// while nothing is typed.
fn draw_countries(s: &mut Sheet, v: &Vpns, list: &List<Hit>, lit: Option<Hit>) {
    let accent = s.pen.theme.primary;
    let p = v.proton.as_deref().expect("laid out for Proton's list");
    let typed = lock(&TYPED).clone();
    let hint = "Type to find a country";
    let search = list.top - FIELD;
    s.field(
        search,
        FIELD,
        Symbol::Search,
        (&typed.text(), &typed),
        hint,
        lit == Some(Hit::Search),
    );
    let (_, countries) = found(v);
    let recent = recent(v);
    let in_use = (v.active())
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
            Hit::Profile(i) => draw_profile(s, &v.profiles[i], top, h, is_lit),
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

/// A country's row: its flag where the others have their button, or its
/// code on one without Proton's app, its name over its best server, and how
/// busy that is.
fn draw_country(s: &mut Sheet, top: f32, c: &Country, on: bool, lit: bool) {
    let accent = s.pen.theme.primary;
    let px = (s.g(lines::PICTURE_WIDTH) * s.pen.scale).round() as u32;
    let badge = match proton::flag(&c.code).map(|flag| icons::icon(&flag, px)) {
        Some(Icon::Ready(pixmap)) => Badge::Picture(pixmap),
        Some(Icon::Coming) => Badge::Coming,
        Some(Icon::Missing) | None => Badge::Text(&c.code),
    };
    let detail = format!("{} · {} · {} servers", c.best.name, c.best.city, c.servers);
    let figure = format!("{}%", c.best.load);
    let line = Line {
        picture: Symbol::Shield,
        on,
        name: &c.name,
        detail: &detail,
        figure: &figure,
    };
    lines::draw_badged(s, top, ROW, &line, accent, lit, badge);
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
    match layout(v).under {
        Under::Countries(list) => list.scroll(&SCROLL, steps),
        _ => false,
    }
}

/// Keys typed while the page is open, which find a country; Enter joins
/// the first found, and Escape empties what was typed before it closes the
/// panel.
pub(in super::super) fn key(key: engine::Key) -> bool {
    use engine::Key;
    let mut typed = lock(&TYPED);
    match typed.key(key) {
        Keyed::Text => {}
        Keyed::Moved => {
            drop(typed);
            link::tell();
            return true;
        }
        Keyed::Paste => {
            clipboard::paste(To::Vpn);
            return true;
        }
        Keyed::Other => match key {
            Key::Escape if !typed.text.is_empty() => typed.clear(),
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
        },
    }
    drop(typed);
    found_again();
    true
}

/// `text` pasted into the search, as though it were typed.
pub(in super::super) fn paste(text: &str) {
    lock(&TYPED).insert(text);
    found_again();
}

/// What is typed changed: the list shows what it finds from its top.
fn found_again() {
    *lock(&SCROLL) = 0.0;
    link::tell();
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
    use renderer::Scene;

    use super::super::panel::{HEIGHT, WIDTH};
    use super::link::File;
    pub(in super::super) use super::link::tests::{acted, read};
    use super::used::tests::{kept, used};
    use super::*;
    use crate::fonts::{Family, SHIPPED};
    use crate::testing::{with_pen, written_in};

    /// What was typed to find a country.
    pub(in super::super) fn typed() -> String {
        lock(&TYPED).text()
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

    /// Where a press is on `wanted`, down the panel at the shipped size.
    fn row_at(v: &Vpns, wanted: Hit) -> Option<f32> {
        (0..HEIGHT as usize)
            .map(|y| y as f32 + 0.5)
            .find(|&y| hit(v, y) == Some(wanted))
    }

    /// `v`'s page drawn at the shipped size, on a card whose top left
    /// corner is the origin.
    fn drawn(v: &Vpns) -> Scene {
        with_pen(|pen| {
            let mut scene = Scene::new();
            let at = Point::new(0.0, 0.0);
            let mut s = Sheet::new(&mut scene, pen, at, SHIPPED, 1.0).wide(WIDTH);
            draw(&mut s, Some(v), None);
            scene
        })
    }

    #[test]
    fn typing_hides_recent_as_it_hides_fastest() {
        let v = sample();
        read(v.clone());
        kept(Vec::new());
        let all = (0..4).map(Hit::Country);
        let others = [Hit::Heading("Other VPNs"), Hit::Profile(1)];
        let heading = Hit::Heading("All countries");
        let plain: Vec<Hit> = std::iter::once(Hit::Fastest)
            .chain(others)
            .chain([heading])
            .chain(all.clone())
            .collect();
        assert_eq!(rows(&v), plain, "without a country used, no Recent");
        kept(vec![used("DE", 2, 1)]);
        let mut grouped = vec![Hit::Fastest, Hit::Heading("Recent"), Hit::Recent(0)];
        grouped.extend(others);
        grouped.push(heading);
        grouped.extend(all);
        assert_eq!(rows(&v), grouped);
        for c in "ger".chars() {
            assert!(key(Key::Char(c)));
        }
        assert_eq!(rows(&v), [Hit::Country(0)], "Germany alone");
        assert!(key(Key::Escape));
        assert_eq!(rows(&v), grouped);
    }

    /// Where across the page the search's caret is drawn, as many times as
    /// it is, and how many of its texts are drawn selected.
    fn carets(v: &Vpns) -> (Vec<f32>, usize) {
        let primary = with_pen(|pen| pen.theme.primary);
        let scene = drawn(v);
        let carets = (scene.shapes.iter())
            .filter(|shape| shape.color() == primary)
            .map(|shape| shape.bounds())
            .filter(|[a, b]| b.x - a.x < 2.0 && b.y - a.y > 10.0)
            .map(|[a, _]| a.x)
            .collect();
        let selected = (scene.shapes.iter())
            .filter(|shape| shape.color() == primary.alpha(0.3))
            .count();
        (carets, selected)
    }

    /// The caret is drawn between the characters it is between, and a
    /// selection, highlighted, in its place.
    #[test]
    fn the_caret_moves_in_the_country_filter() {
        let v = sample();
        read(v.clone());
        for c in "gr".chars() {
            key(Key::Char(c));
        }
        assert!(key(Key::Left));
        assert!(key(Key::Char('e')));
        assert_eq!(typed(), "ger");
        // Its one caret, and nothing selected.
        let caret = || match carets(&v) {
            (carets, 0) if carets.len() == 1 => carets[0],
            drawn => panic!("{drawn:?}"),
        };
        let after_ge = caret();
        assert!(key(Key::End));
        let at_end = caret();
        assert!(key(Key::Home));
        let at_start = caret();
        let width = |text| with_pen(|pen| pen.width(text, 11.0));
        assert!((after_ge - at_start - width("ge")).abs() < 0.01);
        assert!((at_end - at_start - width("ger")).abs() < 0.01);
        assert!(key(Key::Delete));
        assert_eq!(typed(), "er");
        assert!(key(Key::Ctrl('a')));
        assert_eq!(carets(&v), (Vec::new(), 1));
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

    #[test]
    fn other_vpns_join_the_list_as_a_group_that_typing_hides() {
        let v = sample();
        read(v.clone());
        kept(Vec::new());
        let mut grouped = vec![
            Hit::Fastest,
            Hit::Heading("Other VPNs"),
            Hit::Profile(1),
            Hit::Heading("All countries"),
        ];
        grouped.extend((0..4).map(Hit::Country));
        assert_eq!(
            rows(&v),
            grouped,
            "Office, which is no connection to Proton"
        );
        for c in "aus".chars() {
            assert!(key(Key::Char(c)));
        }
        assert_eq!(rows(&v), [Hit::Country(0)], "Austria alone");
        assert!(key(Key::Escape));
        assert_eq!(rows(&v), grouped);
        let mut alone = v;
        alone.profiles.truncate(1);
        let plain: Vec<Hit> = std::iter::once(Hit::Fastest)
            .chain((0..4).map(Hit::Country))
            .collect();
        assert_eq!(
            rows(&alone),
            plain,
            "no group, and no heading over the countries"
        );
    }

    #[test]
    fn the_vpn_page_shows_three_and_a_half_countries_under_the_search() {
        let l = layout(&sample());
        assert!(l.rows.contains(&(Hit::Search, TOP + TITLE, FIELD)));
        let Under::Countries(list) = &l.under else {
            panic!("no list of the countries");
        };
        assert_eq!(list.top, TOP + TITLE + FIELD);
        assert_eq!(list.bottom, BOTTOM - TILE_FOOT);
        assert_eq!(list.bottom - list.top, 3.5 * ROW);
        assert_eq!(l.bottom, BOTTOM);
    }

    #[test]
    fn the_title_s_note_says_where_the_vpn_goes_or_what_refused_it() {
        assert_eq!(note(&sample()), "Frankfurt · load 41%");
        let refused = Vpns {
            failed: Some(("CH#310".into(), "No route to host".into())),
            ..sample()
        };
        assert_eq!(note(&refused), "No route to host", "though DE#775 is up");
        let tailscale = Vpns {
            failed: Some((super::super::tailscale::NAME.into(), "refused".into())),
            ..sample()
        };
        let frankfurt = "Frankfurt · load 41%";
        assert_eq!(note(&tailscale), frankfurt, "Tailscale's page says its own");
        let mut cityless = sample();
        let p = Arc::make_mut(cityless.proton.as_mut().unwrap());
        p.places
            .insert("AT#60".into(), (String::new(), "AT".into(), 22));
        cityless.profiles[0].server = Some("AT#60".into());
        assert_eq!(note(&cityless), "Austria · load 22%", "the country");
        let mut down = sample();
        down.profiles[0].state = State::Down;
        assert_eq!(note(&down), "Proton · 4 countries");
        let mut office = down.clone();
        office.profiles[1].state = State::Up;
        assert_eq!(note(&office), "Office", "no server of Proton's");
        let listless = Vpns {
            proton: None,
            ..down
        };
        assert_eq!(note(&listless), "");
    }

    /// Where it would run into the switch, the note is cut short of it.
    #[test]
    fn the_title_s_note_ends_short_of_the_switch() {
        let short = sample();
        let long = Vpns {
            failed: Some(("CH#310".into(), "x".repeat(200))),
            ..sample()
        };
        for v in [short, long] {
            let scene = drawn(&v);
            let switch = with_pen(|pen| {
                let mut scene = Scene::new();
                let at = Point::new(0.0, 0.0);
                let s = Sheet::new(&mut scene, pen, at, SHIPPED, 1.0).wide(WIDTH);
                lines::switch_rect(&s, TOP)[0].x
            });
            let title = written_in(&scene, Family::Sans, "VPN", 10.0).unwrap();
            assert_eq!(title.len(), 1);
            let words: Vec<[Point; 2]> = (scene.shapes.iter())
                .filter(|s| s.coverage().is_some())
                .map(|s| s.bounds())
                .filter(|[a, b]| (TOP..TOP + TITLE).contains(&((a.y + b.y) / 2.0)))
                .collect();
            assert_eq!(words.len(), 2, "the title and the note");
            let [a, b] = *words.iter().find(|w| **w != title[0]).unwrap();
            assert!(a.x > title[0][1].x, "{a:?} on the title");
            assert!(b.x < switch, "{b:?} past {switch}");
        }
    }

    #[test]
    fn without_proton_s_countries_the_other_vpns_are_rows_under_the_title() {
        let listless = Vpns {
            proton: None,
            ..sample()
        };
        let l = layout(&listless);
        let under = TOP + TITLE;
        let rows = [(Hit::Switch, TOP, TITLE), (Hit::Profile(1), under, ROW)];
        assert_eq!(l.rows, rows);
        assert!(matches!(l.under, Under::Others));
        assert_eq!(
            l.bottom,
            under + ROW + TILE_FOOT,
            "only as long as its rows"
        );
        assert!(!scroll(&listless, 1.0), "nothing to scroll");
        let file = File {
            path: "/downloads/proton-de.conf".into(),
            name: "proton-de.conf".into(),
            server: "DE#775".into(),
        };
        let unconnected = Vpns {
            profiles: vec![sample().profiles[1].clone()],
            library: false,
            files: vec![file],
            ..sample()
        };
        let l = layout(&unconnected);
        assert_eq!(
            l.rows[1..],
            [
                (Hit::Profile(0), under, ROW),
                (Hit::Import(0), under + ROW, ROW)
            ]
        );
        assert!(matches!(l.under, Under::Setup(y) if y == under + ROW));
        assert_eq!(l.bottom, BOTTOM, "to the foot, as with the countries");
    }

    /// A tile of its title alone would not say why it holds nothing.
    #[test]
    fn with_no_vpn_at_all_the_tile_says_none_is_set_up() {
        let none = Vpns::default();
        assert!(matches!(layout(&none).under, Under::Nothing));
        assert_eq!(layout(&none).bottom, TOP + TITLE + ROW + TILE_FOOT);
        let said = written_in(&drawn(&none), Family::Sans, "No VPN set up", 10.5).unwrap();
        assert_eq!(said.len(), 1);
        let middle = (said[0][0].y + said[0][1].y) / 2.0;
        assert!(
            (TOP + TITLE..TOP + TITLE + ROW).contains(&middle),
            "{middle}"
        );
    }

    #[test]
    fn a_press_on_another_vpn_brings_it_up_from_the_list_or_its_row() {
        kept(Vec::new());
        let listless = Vpns {
            proton: None,
            ..sample()
        };
        for v in [sample(), listless] {
            assert!(row_at(&v, Hit::Profile(1)).is_some(), "Office on the page");
            press(&v, Hit::Profile(1));
            assert_eq!(acted(), ["Office"]);
        }
    }
}
