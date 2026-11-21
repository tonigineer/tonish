//! The VPN: on the bar, a shield, checked while a VPN carries the traffic
//! and struck through while none is up; on its panel, the one up, with a
//! switch, the other connections NetworkManager keeps, and Proton's
//! countries, which a click joins the fastest server of, and typing finds.

mod link;
mod proton;

use std::cell::Cell;
use std::sync::Mutex;
use std::time::Duration;

use jiff::Zoned;
use renderer::{Point, RoundedRect, Scene, Window};

use super::lines::{self, Line, ROW};
use super::sheet::{self, HEADER, PAD, SPACE, Sheet};
use super::sound::pictures::Picture;
use super::{Align, Fit, Pen, Pressed, Widget, grown};
use crate::config;
use crate::panel::Orientation;
use crate::sync::lock;
pub(crate) use link::changed;
use link::{Profile, State, Vpns};
use proton::{Country, Server};

pub const NAME: &str = "vpn";

const GAP: f32 = 5.0;
const ROOM: f32 = 6.0;
/// The panel at the shipped size: its width; a tile's title, and the room
/// under its last row; under the last tile; the search line; and how many
/// of the countries' rows show at once, the rest a turn of the wheel away.
const WIDTH: f32 = 360.0;
const TITLE: f32 = 30.0;
const TILE_FOOT: f32 = 6.0;
const FOOT: f32 = 16.0;
const SEARCH: f32 = 34.0;
const SEEN: f32 = 6.5;
/// Where to get a connection to Proton, without one, and its lines' height.
const HELP: [&str; 3] = [
    "No connection to Proton yet.",
    "Download a WireGuard file at account.protonvpn.com,",
    "Downloads › WireGuard: it shows here to import.",
];
const HELP_LINE: f32 = 18.0;

/// What was typed to find a country, and how far the list is scrolled, at
/// the shipped size: the shell hands the keys to [`key`], which has no
/// widget.
static TYPED: Mutex<String> = Mutex::new(String::new());
static SCROLL: Mutex<f32> = Mutex::new(0.0);

#[derive(Clone, Debug, PartialEq)]
pub struct Vpn {
    size: f32,
    k: f32,
    orientation: Orientation,
    label: bool,
    stand_in: bool,
    /// How high the countries' list is, as last laid out.
    list: Cell<f32>,
    /// Whether the panel asked for the VPNs and the downloads to be read
    /// again since it opened, which it does once each time.
    asked: Cell<bool>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Hit {
    Switch,
    Profile(usize),
    Search,
    Fastest,
    Country(usize),
    /// A Proton WireGuard file in the downloads, to import.
    Import(usize),
    Tailscale,
}

/// Where the panel's tiles and rows are down, at the shipped size.
struct Layout {
    current: (f32, f32),
    saved: Option<(f32, f32)>,
    proton: Option<(f32, f32)>,
    /// The window the countries scroll in.
    list: Option<(f32, f32)>,
    rows: Vec<(Hit, f32, f32)>,
    bottom: f32,
}

fn text_w(text: &str, size: f32) -> f32 {
    text.chars().count() as f32 * size * 0.56
}

/// The countries the typed text finds, in name or code, and whether the
/// fastest server leads them, as it does while nothing is typed.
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
    (typed.is_empty() && p.fastest.is_some(), countries)
}

/// Keys typed while the panel is open, which find a country; Enter joins
/// the first found, and Escape empties what was typed before it closes the
/// panel.
pub(crate) fn key(key: engine::Key) -> bool {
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
                let (fastest, countries) = found(&v);
                let server = match (fastest, countries.first()) {
                    (true, _) => v.proton.as_ref().and_then(|p| p.fastest.clone()),
                    (false, Some(c)) => Some(c.best.clone()),
                    _ => None,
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

impl Vpn {
    pub fn new(settings: &config::VpnSettings, size: f32, fit: Fit) -> Self {
        Self {
            size,
            k: fit.scale(size * super::LINE),
            orientation: fit.orientation,
            label: settings.label && fit.orientation == Orientation::Horizontal,
            stand_in: false,
            list: Cell::new(0.0),
            asked: Cell::new(false),
        }
    }

    pub(crate) fn stand_in(&mut self) {
        self.stand_in = true;
    }

    pub(crate) fn across(&self) -> f32 {
        self.size * super::LINE * self.k
    }

    fn high(&self) -> f32 {
        self.size * super::PICTURE
    }

    fn slot(&self) -> f32 {
        super::sound::pictures::square(Picture::Shield, self.high())
    }

    fn g(&self, v: f32) -> f32 {
        grown(self.size, v)
    }

    fn vpns(&self) -> Option<Vpns> {
        match link::vpns() {
            Some(v) => Some(v),
            None => self.stand_in.then(link::sample),
        }
    }

    fn picture(v: &Vpns) -> Picture {
        match v.active() {
            Some(_) if v.carries() => Picture::Guarded,
            Some(_) => Picture::Shield,
            None => Picture::Unguarded,
        }
    }

    /// The name the bar shows: Proton's server, or the connection's.
    fn name(v: &Vpns) -> String {
        match v.active() {
            Some(p) => p.proton().unwrap_or(&p.name).to_owned(),
            None => "Off".into(),
        }
    }

    /// Where Proton's server `name` is, as "Frankfurt, Germany", and how
    /// busy.
    fn place(v: &Vpns, name: &str) -> Option<(String, u8)> {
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

    /// What refused the last change said, where it was not Tailscale's,
    /// or was `name`'s.
    fn failed(v: &Vpns, name: &str) -> Option<String> {
        (v.failed.as_ref())
            .filter(|(what, _)| what != "Tailscale" || name == "Tailscale")
            .map(|(_, e)| e.clone())
    }

    fn layout(&self, v: &Vpns) -> Layout {
        let mut rows = Vec::new();
        let top = HEADER;
        rows.push((Hit::Switch, top, TITLE));
        let mut y = top + TITLE + ROW + TILE_FOOT;
        let current = (top, y);
        let others: Vec<usize> = (0..v.profiles.len())
            .filter(|&i| v.profiles[i].proton().is_none())
            .collect();
        let saved = (!others.is_empty() || v.tailscale.is_some()).then(|| {
            let top = y + SPACE;
            y = top + TITLE;
            if v.tailscale.is_some() {
                rows.push((Hit::Tailscale, y, ROW));
                y += ROW;
            }
            for i in others {
                rows.push((Hit::Profile(i), y, ROW));
                y += ROW;
            }
            y += TILE_FOOT;
            (top, y)
        });
        let mut list = None;
        let proton = v.proton.as_ref().map(|_| {
            let top = y + SPACE;
            y = top + TITLE;
            if v.proton_profile().is_some() || v.library {
                rows.push((Hit::Search, y, SEARCH));
                y += SEARCH;
                list = Some((y, y + SEEN * ROW));
                y += SEEN * ROW;
            } else if v.files.is_empty() {
                y += HELP.len() as f32 * HELP_LINE + 12.0;
            } else {
                for i in 0..v.files.len() {
                    rows.push((Hit::Import(i), y, ROW));
                    y += ROW;
                }
            }
            y += TILE_FOOT;
            (top, y)
        });
        Layout {
            current,
            saved,
            proton,
            list,
            rows,
            bottom: y,
        }
    }

    fn hit(&self, v: &Vpns, at: Point, p0: Point) -> Option<Hit> {
        let (x, y) = ((at.x - p0.x) / self.g(1.0), (at.y - p0.y) / self.g(1.0));
        if !(sheet::INSET..=WIDTH - sheet::INSET).contains(&x) {
            return None;
        }
        let l = self.layout(v);
        if let Some((top, bottom)) = l.list
            && (top..bottom).contains(&y)
        {
            let (fastest, countries) = found(v);
            let i = ((y - top + *lock(&SCROLL)) / ROW).floor() as usize;
            return match (fastest, i) {
                (true, 0) => Some(Hit::Fastest),
                (true, i) => (i <= countries.len()).then(|| Hit::Country(i - 1)),
                (false, i) => (i < countries.len()).then_some(Hit::Country(i)),
            };
        }
        (l.rows.into_iter())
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
        let mut s = Sheet::new(scene, pen, p0, self.size, fade).wide(WIDTH);
        let accent = s.pen.theme.primary;
        let (left, right) = (s.left(), s.right());
        let size = self.size;
        let g = |v| grown(size, v);
        let Some(v) = self.vpns() else {
            heading(
                &mut s,
                p0,
                g,
                (left, right),
                Picture::Unguarded,
                ("VPN", "Looking for NetworkManager…"),
            );
            return;
        };
        let active = v.active().cloned();
        let subtitle = match (&v.pending, &active) {
            (Some(p), _) => format!("Connecting to {p}…"),
            (None, Some(p)) => {
                let name = p.proton().unwrap_or(&p.name);
                match Self::place(&v, name) {
                    Some((place, _)) => format!("{name} · {place}"),
                    None => name.to_owned(),
                }
            }
            (None, None) => "Not connected".into(),
        };
        heading(
            &mut s,
            p0,
            g,
            (left, right),
            Self::picture(&v),
            ("VPN", &subtitle),
        );
        let lit = pointer.and_then(|at| self.hit(&v, at, p0));
        let l = self.layout(&v);

        let (top, bottom) = l.current;
        s.tile(left, right, top, bottom);
        s.tile_title(left, right, top, "Connection", "");
        let on = active.is_some() || v.pending.is_some();
        lines::draw_switch(&mut s, top, on, lit == Some(Hit::Switch));
        let row = top + TITLE;
        match &active {
            Some(p) => {
                let shown = p.proton().unwrap_or(&p.name);
                let (name, detail) = match Self::place(&v, shown) {
                    Some((place, load)) => (
                        format!("{shown} · {place}"),
                        format!("Proton · WireGuard · load {load}%"),
                    ),
                    None => {
                        let kind = if p.wireguard { "WireGuard" } else { "VPN" };
                        (shown.to_owned(), format!("{kind} · {}", p.device))
                    }
                };
                let detail = Self::failed(&v, &p.name).unwrap_or(detail);
                let figure = match p.state {
                    State::Going => "connecting",
                    State::Up if p.device == v.route => "in use",
                    State::Up => "up",
                    State::Down => "down",
                };
                let line = Line {
                    picture: Self::picture(&v),
                    on: v.carries(),
                    name: &name,
                    detail: &detail,
                    figure,
                };
                lines::draw(&mut s, row, ROW, &line, accent, false);
            }
            None => {
                let detail = Self::failed(&v, "").unwrap_or_else(|| {
                    if v.route.is_empty() {
                        "Offline".into()
                    } else {
                        format!("The traffic goes out through {}", v.route)
                    }
                });
                let name = v.pending.as_deref().unwrap_or("Not connected");
                let line = Line {
                    picture: Picture::Unguarded,
                    on: false,
                    name,
                    detail: &detail,
                    figure: if v.pending.is_some() {
                        "connecting"
                    } else {
                        "off"
                    },
                };
                lines::draw(&mut s, row, ROW, &line, accent, false);
            }
        }

        if let Some((top, bottom)) = l.saved {
            s.tile(left, right, top, bottom);
            s.tile_title(left, right, top, "Saved", "");
        }
        for &(hit, top, h) in &l.rows {
            if let (Hit::Tailscale, Some(t)) = (hit, &v.tailscale) {
                let going = v.pending.as_deref() == Some("Tailscale");
                let detail = Self::failed(&v, "Tailscale").unwrap_or_else(|| t.detail.clone());
                let figure = match (going, t.state) {
                    (true, _) | (_, State::Going) => "…",
                    (_, State::Up) => "up",
                    (_, State::Down) => "connect",
                };
                let line = Line {
                    picture: Picture::Shield,
                    on: t.state == State::Up,
                    name: "Tailscale",
                    detail: &detail,
                    figure,
                };
                lines::draw(&mut s, top, h, &line, accent, lit == Some(hit));
            }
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
                    picture: Picture::Shield,
                    on: p.state == State::Up,
                    name: &p.name,
                    detail: &detail,
                    figure,
                };
                lines::draw(&mut s, top, h, &line, accent, lit == Some(hit));
            }
        }

        let Some((top, bottom)) = l.proton else {
            return;
        };
        let p = v.proton.as_deref().unwrap();
        s.tile(left, right, top, bottom);
        let note = format!("{} countries", p.countries.len());
        s.tile_title(left, right, top, "Proton VPN", &note);
        let Some((list_top, list_bottom)) = l.list else {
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
                let detail = match Self::place(&v, &f.server) {
                    Some((place, _)) => format!("{} · {place}", f.server),
                    None => f.server.clone(),
                };
                let line = Line {
                    picture: Picture::Shield,
                    on: false,
                    name: &f.name,
                    detail: &detail,
                    figure: "import",
                };
                lines::draw(&mut s, top, h, &line, accent, lit == Some(hit));
            }
            return;
        };
        self.draw_search(&mut s, list_top - SEARCH, lit == Some(Hit::Search));
        let (fastest, countries) = found(&v);
        let in_use = (active.as_ref())
            .and_then(Profile::proton)
            .and_then(|name| p.places.get(name))
            .map(|(_, code, _)| code.clone());
        let window = [
            Point::new(left, p0.y + s.g(list_top)),
            Point::new(right, p0.y + s.g(list_bottom)),
        ];
        let before = s.scene.set_window(Some(Window {
            rect: window,
            fade: [0.0, s.g(8.0), 0.0, s.g(16.0)],
        }));
        let scroll = *lock(&SCROLL);
        let mut y = list_top - scroll;
        let count = countries.len() + usize::from(fastest);
        if fastest && let Some(f) = &p.fastest {
            if y + ROW > list_top && y < list_bottom {
                let country = p
                    .country(&f.country)
                    .map_or(f.country.as_str(), |c| &c.name);
                let detail = format!("{country} · {} · {}", f.name, f.city);
                let figure = format!("{}%", f.load);
                let line = Line {
                    picture: Picture::Bolt,
                    on: false,
                    name: "Fastest",
                    detail: &detail,
                    figure: &figure,
                };
                lines::draw(&mut s, y, ROW, &line, accent, lit == Some(Hit::Fastest));
            }
            y += ROW;
        }
        for (i, c) in countries.iter().enumerate() {
            if y + ROW > list_top && y < list_bottom {
                let on = in_use.as_deref() == Some(c.code.as_str());
                let lit = lit == Some(Hit::Country(i));
                draw_country(&mut s, y, c, on, accent, lit);
            }
            y += ROW;
        }
        if countries.is_empty() {
            lines::draw_empty(&mut s, list_top, "No country by that name");
        }
        s.scene.set_window(before);
        let content = count as f32 * ROW;
        self.list.set(content);
        let view = list_bottom - list_top;
        if content > view {
            let (share, most) = (view / content, content - view);
            let track = s.g(view);
            let thumb = track * share;
            let y0 = p0.y + s.g(list_top) + (track - thumb) * (scroll / most).min(1.0);
            let x = right - s.g(4.0);
            s.scene.push(RoundedRect {
                p0: Point::new(x - 1.5, y0),
                p1: Point::new(x + 1.5, y0 + thumb),
                radii: [1.5; 4],
                color: s.ink(0.25),
            });
        }
    }

    /// The line what is typed shows on, with a lens, and a caret after it.
    fn draw_search(&self, s: &mut Sheet, top: f32, lit: bool) {
        let typed = lock(&TYPED).clone();
        let (left, right) = (s.left(), s.right());
        let y0 = s.p0.y + s.g(top + 3.0);
        let y1 = s.p0.y + s.g(top + SEARCH - 5.0);
        s.scene.push(RoundedRect {
            p0: Point::new(left + s.g(PAD - 4.0), y0),
            p1: Point::new(right - s.g(PAD - 4.0), y1),
            radii: [s.g(9.0); 4],
            color: s.ink(if lit { 0.08 } else { 0.05 }),
        });
        let middle = (y0 + y1) / 2.0;
        let x = left + s.g(PAD + 6.0);
        let ink = s.ink(0.5);
        lines::picture(s, Picture::Lens, Point::new(x, middle), s.g(14.0), ink);
        let size = s.g(11.0);
        let tx = x + s.g(14.0);
        let at = Point::new(tx, middle - s.pen.capitals(0.0, size));
        if typed.is_empty() {
            let ink = s.ink(0.35);
            s.pen.write(
                s.scene,
                "Type to find a country",
                at,
                Align::Start,
                size,
                ink,
            );
        } else {
            let ink = s.ink(0.92);
            s.pen.write(s.scene, &typed, at, Align::Start, size, ink);
            let w = s.pen.width(&typed, size);
            let caret = s.faded(s.pen.theme.primary);
            s.scene.push(RoundedRect {
                p0: Point::new(tx + w + s.g(2.0), middle - s.g(7.0)),
                p1: Point::new(tx + w + s.g(3.5), middle + s.g(7.0)),
                radii: [0.5; 4],
                color: caret,
            });
        }
    }
}

/// A country's row: its code on the button, where the others have a
/// picture, its name over its best server, and how busy that is.
fn draw_country(s: &mut Sheet, top: f32, c: &Country, on: bool, accent: renderer::Rgba, lit: bool) {
    let detail = format!("{} · {} · {} servers", c.best.name, c.best.city, c.servers);
    let figure = format!("{}%", c.best.load);
    let line = Line {
        picture: Picture::Shield,
        on,
        name: &c.name,
        detail: &detail,
        figure: &figure,
    };
    lines::draw_badged(s, top, ROW, &line, accent, lit, Some(&c.code));
}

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

impl Widget for Vpn {
    fn name(&self) -> &'static str {
        NAME
    }

    fn length(&self) -> f32 {
        let Some(v) = self.vpns() else {
            return 0.0;
        };
        let text = (self.label).then(|| GAP + text_w(&Self::name(&v), self.size));
        (self.slot() + 2.0 * ROOM + text.unwrap_or(0.0)) * self.k
    }

    fn draw(&self, scene: &mut Scene, center: Point, pen: &mut Pen) {
        let Some(v) = self.vpns() else {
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
        let up = v.active().is_some();
        let ink = theme.on_surface.alpha(if up { 0.9 } else { 0.45 });
        let picture = Self::picture(&v);
        let side = super::sound::pictures::square(picture, self.high()) * k;
        let px = (side * pen.scale).round() as usize;
        let pixmap = super::sound::pictures::pixmap(picture, px, ink);
        let at = Point::new(c.x - side / 2.0, c.y - side / 2.0);
        scene.push(renderer::Bitmap::new(pixmap, at, pen.scale, 1.0));
        if self.label {
            let size = self.size * k;
            let at = Point::new(x0 + slot + GAP * k, center.y - pen.capitals(0.0, size));
            let ink = theme.on_surface.alpha(if up { 0.9 } else { 0.5 });
            pen.write(scene, &Self::name(&v), at, Align::Start, size, ink);
        }
    }

    fn show(&self, _now: &Zoned) -> String {
        match self.vpns() {
            Some(v) => match v.active() {
                Some(p) => format!("{} on {}", p.name, p.device),
                None => "off".into(),
            },
            None => "no NetworkManager".into(),
        }
    }

    fn panel_size(&self) -> (f32, f32) {
        let h = self
            .vpns()
            .map_or(HEADER, |v| self.layout(&v).bottom + FOOT);
        (self.g(WIDTH), self.g(h))
    }

    fn hover(&self, _now: &Zoned) -> Option<super::Hover> {
        use super::hover::{Mark, Tone};
        let v = self.vpns()?;
        let Some(p) = v.active() else {
            return Some(super::Hover::titled("VPN off"));
        };
        let name = p.proton().unwrap_or(&p.name);
        let mut h = super::Hover::titled(name.to_owned());
        if let Some((place, load)) = Self::place(&v, name) {
            h = h.item(Mark::Dot, Tone::Accent, place);
            h = h.meter(
                Mark::Dot,
                Tone::Accent,
                f32::from(load) / 100.0,
                format!("load {load}%"),
            );
        }
        if v.carries() {
            h = h.item(
                Mark::Dot,
                Tone::Second,
                format!("Traffic through {}", p.device),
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
        // A file downloaded since, or a change NetworkManager has not
        // told of, shows on opening.
        if !self.asked.replace(true) && !self.stand_in {
            link::ask();
        }
        self.draw_card(scene, p0, fade, pointer, pen);
    }

    fn press_panel(&self, at: Point, [p0, _]: [Point; 2]) -> Pressed {
        let Some(v) = link::vpns() else {
            return Pressed::Nothing;
        };
        match self.hit(&v, at, p0) {
            Some(Hit::Switch) => match (v.active(), v.proton_profile(), v.files.first()) {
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
            Some(Hit::Tailscale) => {
                if let Some(t) = &v.tailscale {
                    link::tailscale_set(t.state == State::Down);
                }
            }
            Some(Hit::Import(i)) => {
                if let Some(f) = v.files.get(i) {
                    link::import(f);
                }
            }
            Some(Hit::Profile(i)) => {
                let p = &v.profiles[i];
                if p.state == State::Down {
                    link::up(p);
                } else {
                    link::down(p);
                }
            }
            Some(Hit::Fastest) => {
                if let Some(s) = v.proton.as_ref().and_then(|p| p.fastest.clone()) {
                    link::join(&v, &s);
                }
            }
            Some(Hit::Country(i)) => {
                let server: Option<Server> = found(&v).1.get(i).map(|c| c.best.clone());
                if let Some(s) = server {
                    link::join(&v, &s);
                }
            }
            Some(Hit::Search) => {
                lock(&TYPED).clear();
                *lock(&SCROLL) = 0.0;
            }
            None => return Pressed::Nothing,
        }
        Pressed::Redraw
    }

    fn pressable(&self, at: Point, [p0, _]: [Point; 2]) -> bool {
        self.vpns().is_some_and(|v| self.hit(&v, at, p0).is_some())
    }

    fn follows_pointer(&self) -> bool {
        true
    }

    fn scroll_panel(&self, _at: Point, _rect: [Point; 2], steps: f32) -> bool {
        let view = SEEN * ROW;
        let most = (self.list.get() - view).max(0.0);
        let mut scroll = lock(&SCROLL);
        let before = *scroll;
        *scroll = (before + steps * ROW).clamp(0.0, most);
        *scroll != before
    }

    fn panel_closed(&self) {
        self.asked.set(false);
        lock(&TYPED).clear();
        *lock(&SCROLL) = 0.0;
    }

    fn next_change(&self, _now: &Zoned) -> Option<Duration> {
        None
    }
}
