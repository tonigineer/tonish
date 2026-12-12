//! The interfaces the traffic widget can count, as its panel lists them for
//! picking: each card, tunnel and the loopback on a line of its own, and
//! the bridges and the containers' links on one line each, since a machine
//! with Docker has dozens of them, which come and go with the containers.
//! The settings name those two by their kind, `bridges` and `containers`,
//! for the same reason. A line shows its kind as an icon and whether it is
//! up as a dot, and with the pointer on it, its addresses and the rest that
//! matters about it.

use std::collections::HashMap;
use std::path::Path;
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};

use renderer::{Circle, Point, Rgba, RoundedRect, Scene, Shape};

use super::bar::bar;
use super::card::{INSET, PAIR_UNDER, PAIR_WIDTH, inside};
use super::{Net, Reading};
use crate::changes::Value;
use crate::fonts::{Face, Family};
use crate::icons::symbols::Symbol;
use crate::units::human;
use crate::widgets::sheet::{self, card};
use crate::widgets::{Align, Pen, Pressed};

/// At the shipped size, the list: its width, its lines' depth, and the
/// least they shrink to so that every line fits above the panel's foot,
/// `LIST_FOOT` deep, where it ends whatever it holds; and the room between
/// it and the card beside it that tells of the line under the pointer,
/// which is as deep as the list, so that the two stand alike and the card
/// keeps its place from line to line.
const LIST_W: f32 = 168.0;
const LIST_LINE: f32 = 24.0;
const LIST_LEAST: f32 = 18.0;
const LIST_FOOT: f32 = 8.0;
const TIP_APART: f32 = 8.0;

/// Whether the list is open: shared by every monitor's widget, and kept
/// here rather than in the widget, which the settings make anew at each
/// pick in the list.
static OPEN: AtomicBool = AtomicBool::new(false);

pub(super) fn is_open() -> bool {
    OPEN.load(Ordering::Relaxed)
}

pub(super) fn open() {
    OPEN.store(true, Ordering::Relaxed);
}

pub(super) fn close() {
    OPEN.store(false, Ordering::Relaxed);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Kind {
    Wired,
    Wireless,
    Tunnel,
    Bridge,
    Container,
    Loopback,
    Other,
}

impl Kind {
    pub(super) fn of(name: &str) -> Self {
        let sys = Path::new("/sys/class/net").join(name);
        if name == "lo" {
            Kind::Loopback
        } else if sys.join("wireless").exists() || sys.join("phy80211").exists() {
            Kind::Wireless
        } else if sys.join("device").exists() {
            Kind::Wired
        } else if sys.join("bridge").exists() {
            Kind::Bridge
        } else if name.starts_with("veth") {
            Kind::Container
        } else if read(sys.join("type")) == "65534" || name.starts_with("wg") {
            // No link layer, as tun devices and WireGuard have.
            Kind::Tunnel
        } else {
            Kind::Other
        }
    }

    pub(super) fn card(self) -> bool {
        matches!(self, Kind::Wired | Kind::Wireless)
    }

    /// Its picture on the list's lines, and before its name under the
    /// panel's title.
    pub(super) fn symbol(self) -> Symbol {
        match self {
            Kind::Wired => Symbol::Wired,
            Kind::Wireless => Symbol::Wifi(2),
            Kind::Tunnel => Symbol::Lock,
            Kind::Bridge => Symbol::Bridge,
            Kind::Container => Symbol::Container,
            Kind::Loopback => Symbol::Loopback,
            Kind::Other => Symbol::Virtual,
        }
    }

    fn word(self) -> &'static str {
        match self {
            Kind::Wired => "Wired",
            Kind::Wireless => "Wireless",
            Kind::Tunnel => "Tunnel",
            Kind::Bridge => "Bridge",
            Kind::Container => "Container link",
            Kind::Loopback => "Loopback",
            Kind::Other => "Virtual",
        }
    }

    /// What the settings call the kind's interfaces counted together.
    fn token(self) -> Option<&'static str> {
        match self {
            Kind::Bridge => Some("bridges"),
            Kind::Container => Some("containers"),
            _ => None,
        }
    }

    fn group_name(self) -> &'static str {
        match self {
            Kind::Bridge => "Bridges",
            Kind::Container => "Containers",
            _ => self.word(),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Interface {
    pub(super) name: String,
    pub(super) kind: Kind,
    pub(super) up: bool,
    /// Bytes received and sent since boot.
    pub(super) rx: u64,
    pub(super) tx: u64,
}

/// What the hover tells of an interface, read while the list is open.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Details {
    v4: Vec<String>,
    v6: Vec<String>,
    mac: String,
    mtu: String,
    /// Mb/s, which only cards that have a link know.
    speed: Option<u32>,
    driver: Option<String>,
    /// dBm, for a wireless card.
    signal: Option<f32>,
}

fn read(path: impl AsRef<Path>) -> String {
    std::fs::read_to_string(path)
        .map(|s| s.trim().to_owned())
        .unwrap_or_default()
}

/// Every interface's details. The addresses come from iproute2's `ip`,
/// which every distribution has, rather than from `getifaddrs`, which would
/// take `libc`; the rest from sysfs and `/proc/net/wireless`.
pub(super) fn details() -> HashMap<String, Details> {
    let mut out: HashMap<String, Details> = HashMap::new();
    let ip = crate::children::output(Command::new("ip").args(["-brief", "addr"]));
    if let Err(e) = &ip {
        tracing::debug!("the interfaces' addresses are unknown without ip: {e}");
    }
    if let Ok(o) = ip {
        for line in String::from_utf8_lossy(&o.stdout).lines() {
            let mut f = line.split_whitespace();
            let Some(name) = f.next() else {
                continue;
            };
            // A veth's peer: "vethcc03c6a@if2".
            let name = name.split('@').next().unwrap_or(name);
            let d = out.entry(name.to_owned()).or_default();
            for a in f.skip(1) {
                if a.contains(':') {
                    d.v6.push(a.into());
                } else {
                    d.v4.push(a.into());
                }
            }
        }
    }
    if let Ok(dir) = std::fs::read_dir("/sys/class/net") {
        for e in dir.flatten() {
            let sys = e.path();
            let d = out
                .entry(e.file_name().to_string_lossy().into_owned())
                .or_default();
            d.mac = read(sys.join("address"));
            d.mtu = read(sys.join("mtu"));
            d.speed = read(sys.join("speed"))
                .parse::<i64>()
                .ok()
                .filter(|s| *s > 0)
                .map(|s| s as u32);
            d.driver = std::fs::read_link(sys.join("device/driver"))
                .ok()
                .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()));
        }
    }
    // "wlan0: 0000   70.  -40.  -256 ...": the third field is the level.
    if let Ok(w) = std::fs::read_to_string("/proc/net/wireless") {
        for line in w.lines().skip(2) {
            let Some((name, rest)) = line.split_once(':') else {
                continue;
            };
            let level = (rest.split_whitespace().nth(2))
                .and_then(|v| v.trim_end_matches('.').parse::<f32>().ok());
            if let Some(d) = out.get_mut(name.trim()) {
                d.signal = level;
            }
        }
    }
    out
}

/// A line of the list.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Item {
    Every,
    One(String),
    Group(Kind),
}

/// The lines: every card, the cards, the tunnels and the rest on lines of
/// their own, each group, and the loopback last.
fn items(every: &[Interface]) -> Vec<Item> {
    let mut out = vec![Item::Every];
    let ones = |kind: Kind| {
        (every.iter())
            .filter(move |i| i.kind == kind)
            .map(|i| Item::One(i.name.clone()))
    };
    for kind in [Kind::Wired, Kind::Wireless, Kind::Tunnel, Kind::Other] {
        out.extend(ones(kind));
    }
    for kind in [Kind::Bridge, Kind::Container] {
        if every.iter().any(|i| i.kind == kind) {
            out.push(Item::Group(kind));
        }
    }
    out.extend(ones(Kind::Loopback));
    out
}

/// The interfaces `item` stands for.
fn members<'a>(item: &Item, every: &'a [Interface]) -> Vec<&'a Interface> {
    let of = |f: &dyn Fn(&Interface) -> bool| every.iter().filter(|i| f(i)).collect();
    match item {
        Item::Every => of(&|i| i.kind.card()),
        Item::One(name) => of(&|i| i.name == *name),
        Item::Group(kind) => of(&|i| i.kind == *kind),
    }
}

/// Whether `adapters` from the settings count `i`.
pub(super) fn counted(adapters: &[String], i: &Interface) -> bool {
    if adapters.is_empty() {
        return i.kind.card();
    }
    adapters
        .iter()
        .any(|a| *a == i.name || Some(a.as_str()) == i.kind.token())
}

/// The adapters after `item` is picked: every card for none, or the ones
/// counted now, as names and kinds, with `item` added or taken out. `None`
/// for no change, as for taking out the last one.
fn picked(adapters: &[String], item: &Item, every: &[Interface]) -> Option<Vec<String>> {
    if *item == Item::Every {
        return (!adapters.is_empty()).then(Vec::new);
    }
    let mut now: Vec<String> = if adapters.is_empty() {
        (every.iter())
            .filter(|i| i.kind.card())
            .map(|i| i.name.clone())
            .collect()
    } else {
        adapters.to_vec()
    };
    let names: Vec<String> = match item {
        Item::Group(kind) => kind.token().map(String::from).into_iter().collect(),
        Item::One(name) => vec![name.clone()],
        Item::Every => Vec::new(),
    };
    if names.iter().all(|n| now.contains(n)) {
        now.retain(|n| !names.contains(n));
    } else {
        now.extend(
            names
                .into_iter()
                .filter(|n| !now.contains(n))
                .collect::<Vec<_>>(),
        );
    }
    (!now.is_empty()).then_some(now)
}

impl Net {
    /// The list, under the interfaces counted, at the panel's left, its
    /// lines as deep as the panel leaves room for: its rect and each line's.
    /// The panel is wider than it is tall, so the list keeps to its left
    /// and leaves the right to the card that tells of a line.
    fn menu(
        &self,
        [p0, p1]: [Point; 2],
        every: &[Interface],
    ) -> ([Point; 2], Vec<([Point; 2], Item)>) {
        let g = |v| self.grown(v);
        let items = items(every);
        let top = p0.y + g(PAIR_UNDER + 12.0);
        let bottom = p1.y - g(LIST_FOOT);
        let room = bottom - top - g(12.0);
        let line = (room / items.len().max(1) as f32).clamp(g(LIST_LEAST), g(LIST_LINE));
        let x0 = p0.x + g(INSET);
        let right = x0 + g(LIST_W);
        let lines: Vec<_> = (items.into_iter().enumerate())
            .map(|(k, item)| {
                let y = top + g(6.0) + line * k as f32;
                let r = [
                    Point::new(x0 + g(4.0), y),
                    Point::new(right - g(4.0), y + line),
                ];
                (r, item)
            })
            .collect();
        let bottom = bottom.max(top + g(12.0) + line * lines.len() as f32);
        ([Point::new(x0, top), Point::new(right, bottom)], lines)
    }

    /// The open list over the panel `rect`, with the line under `pointer`
    /// lit and what it stands for on a card by it.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn draw_menu(
        &self,
        scene: &mut Scene,
        pen: &mut Pen,
        rect: [Point; 2],
        pointer: Option<Point>,
        fade: f32,
        r: &Reading,
    ) {
        let (every, details) = (&r.every[..], &r.details);
        let g = |v: f32| self.grown(v);
        let on = pen.theme.on_surface;
        let ink = |a: f32| on.alpha(a * fade);
        let surface = pen.theme.surface.alpha(fade);
        let primary = pen.theme.primary.faded(fade);
        let (frame, lines) = self.menu(rect, every);
        sheet::shadow(scene, frame, g(10.0), &pen.shadow.faded(fade), rect);
        card(scene, frame, g(10.0), surface, ink(0.06), ink(0.1));
        let mut hovered = None;
        for (r @ [r0, r1], item) in &lines {
            if pointer.is_some_and(|p| inside(*r, p)) {
                hovered = Some(item.clone());
                scene.push(RoundedRect {
                    p0: *r0,
                    p1: *r1,
                    radii: [g(6.0); 4],
                    color: ink(0.07),
                });
            }
            let y = (r0.y + r1.y) / 2.0;
            let members = members(item, every);
            let count = members
                .iter()
                .filter(|i| counted(&self.adapters, i))
                .count();
            let checked = match item {
                Item::Every => self.adapters.is_empty(),
                _ => !members.is_empty() && count == members.len(),
            };
            // The box: filled when it counts all it stands for, a dash in
            // it when only some.
            let bx = r0.x + g(8.0);
            let check = [
                Point::new(bx, y - g(6.0)),
                Point::new(bx + g(12.0), y + g(6.0)),
            ];
            let fill = if checked { primary } else { ink(0.12) };
            scene.push(RoundedRect {
                p0: check[0],
                p1: check[1],
                radii: [g(3.0); 4],
                color: fill,
            });
            if !checked && count > 0 && *item != Item::Every {
                scene.push(bar(bx + g(3.0), y - g(1.0), g(6.0), g(2.0), primary));
            }
            let (name, kind) = match item {
                Item::Every => ("Every card".to_owned(), None),
                Item::One(n) => (n.clone(), members.first().map(|i| i.kind)),
                Item::Group(k) => (k.group_name().to_owned(), Some(*k)),
            };
            let a = if checked || count > 0 { 0.9 } else { 0.6 };
            if let Some(kind) = kind {
                let at = Point::new(bx + g(26.0), y);
                pen.icon(scene, kind.symbol(), at, g(13.0), ink(a * 0.8));
            }
            let text = Point::new(bx + g(40.0), y);
            pen.write(scene, &name, text, Align::Start, g(11.0), ink(a));
            // Whether it is up: a dot in the good colour, or a ring.
            let dot = Point::new(r1.x - g(10.0), y);
            if *item != Item::Every {
                let up = members.iter().any(|i| i.up);
                let shape = Circle {
                    center: dot,
                    r: g(3.0),
                    color: if up {
                        self.colors.get().good.faded(fade)
                    } else {
                        Rgba::from_hex(0, 0.0)
                    },
                };
                if up {
                    scene.push(shape);
                } else {
                    scene.push(shape.outline(g(1.2), ink(0.35)));
                }
            }
            if let Item::Group(_) = item {
                let n = Point::new(dot.x - g(10.0), y);
                let text = members.len().to_string();
                pen.write(scene, &text, n, Align::End, g(9.5), ink(0.4));
            }
        }
        if let Some(item) = hovered {
            let beside = [
                Point::new(frame[1].x + g(TIP_APART), frame[0].y),
                Point::new(rect[0].x + g(PAIR_WIDTH - INSET), frame[1].y),
            ];
            self.draw_tip(scene, pen, rect, beside, &item, every, details, fade);
        }
    }

    /// What a line of the list stands for, on the card `frame` beside it
    /// over the panel `rect`, its lines from the top, those that don't fit
    /// left out.
    #[allow(clippy::too_many_arguments)]
    fn draw_tip(
        &self,
        scene: &mut Scene,
        pen: &mut Pen,
        rect: [Point; 2],
        frame @ [Point { x: x0, y: y0 }, Point { x: x1, y: y1 }]: [Point; 2],
        item: &Item,
        every: &[Interface],
        details: &HashMap<String, Details>,
        fade: f32,
    ) {
        let g = |v: f32| self.grown(v);
        let on = pen.theme.on_surface;
        let ink = |a: f32| on.alpha(a * fade);
        let (title, note, lines) = tip(item, every, details);
        let (pad, line, head) = (g(8.0), g(13.0), g(18.0));
        let height = |n: usize| 2.0 * pad + head + line * n as f32;
        // The values in a column after the widest label, in the plain
        // monospace, each on as many lines as it takes: an IPv6 address
        // and its label are wider than the card.
        let (small, face) = (g(9.5), Face::Of(Family::Sans));
        let labels = (lines.iter())
            .map(|(label, _)| pen.width(label, small))
            .fold(0.0, f32::max);
        let x = x0 + pad + labels + g(12.0);
        let room = x1 - pad - x;
        let mut lines: Vec<(String, String)> = (lines.into_iter())
            .flat_map(|(label, value)| {
                let pieces = broken(pen, face, &value, small, room);
                (pieces.into_iter().enumerate()).map(move |(k, piece)| {
                    (if k == 0 { label.clone() } else { String::new() }, piece)
                })
            })
            .collect();
        while lines.len() > 1 && height(lines.len()) > y1 - y0 {
            lines.pop();
        }
        let surface = pen.theme.surface.alpha(fade);
        sheet::shadow(scene, frame, g(10.0), &pen.shadow.faded(fade), rect);
        card(scene, frame, g(10.0), surface, ink(0.06), ink(0.1));
        let y = y0 + pad + head / 2.0 - g(2.0);
        let at = Point::new(x0 + pad, y);
        pen.write(scene, &title, at, Align::Start, g(11.5), ink(0.95));
        let at = Point::new(x1 - pad, y);
        pen.write(scene, &note, at, Align::End, g(9.5), ink(0.45));
        for (k, (label, value)) in lines.iter().enumerate() {
            let y = y0 + pad + head + line * (k as f32 + 0.5);
            let at = Point::new(x0 + pad, y);
            pen.write(scene, label, at, Align::Start, small, ink(0.45));
            pen.write_in(
                face,
                scene,
                value,
                Point::new(x, y),
                Align::Start,
                small,
                ink(0.85),
            );
        }
    }

    /// A press at `at` while the list is open over the card `rect`: a
    /// line picks, and a press beside the list closes it.
    pub(super) fn press_menu(&self, at: Point, rect: [Point; 2], every: &[Interface]) -> Pressed {
        let (frame, lines) = self.menu(rect, every);
        if !inside(frame, at) {
            close();
            return Pressed::Redraw;
        }
        let Some((_, item)) = lines.into_iter().find(|(r, _)| inside(*r, at)) else {
            return Pressed::Nothing;
        };
        match picked(&self.adapters, &item, every) {
            Some(list) => Pressed::Change(vec![("net.adapters", Value::List(list))]),
            None => Pressed::Nothing,
        }
    }

    pub(super) fn menu_pressable(&self, at: Point, rect: [Point; 2], every: &[Interface]) -> bool {
        let (_, lines) = self.menu(rect, every);
        lines.iter().any(|(r, _)| inside(*r, at))
    }
}

/// `text` on as many lines as it takes in `room` at `size`, each broken
/// after a colon, a comma or a space, as addresses and lists break, and cut
/// short with an ellipsis only where a piece has none of them.
fn broken(pen: &mut Pen, face: Face, text: &str, size: f32, room: f32) -> Vec<String> {
    let mut lines = Vec::new();
    let mut rest = text;
    while !rest.is_empty() {
        if pen.width_in(face, rest, size) <= room {
            lines.push(rest.to_owned());
            break;
        }
        let cut = (rest.char_indices())
            .filter(|&(_, c)| matches!(c, ':' | ',' | ' '))
            .map(|(i, c)| i + c.len_utf8())
            .rev()
            .find(|&end| pen.width_in(face, rest[..end].trim_end(), size) <= room);
        let Some(end) = cut else {
            lines.push(fitted(pen, face, rest, size, room));
            break;
        };
        lines.push(rest[..end].trim_end().to_owned());
        rest = rest[end..].trim_start();
    }
    lines
}

/// `text` as it fits in `room` at `size`: whole, or cut short with an
/// ellipsis.
fn fitted(pen: &mut Pen, face: Face, text: &str, size: f32, room: f32) -> String {
    if pen.width_in(face, text, size) <= room {
        return text.to_owned();
    }
    let mut chars: Vec<char> = text.chars().collect();
    while chars.len() > 1 {
        chars.pop();
        let cut: String = chars.iter().collect::<String>() + "…";
        if pen.width_in(face, &cut, size) <= room {
            return cut;
        }
    }
    "…".into()
}

/// What an interface or a group received and sent since boot, on one line,
/// in the words of the panel's figures.
fn since_boot(rx: u64, tx: u64) -> String {
    format!(
        "{} down, {} up",
        human(rx as f32, "B"),
        human(tx as f32, "B")
    )
}

/// The hover's title, what it says beside the title, and its lines, each
/// a label and a value.
fn tip(
    item: &Item,
    every: &[Interface],
    details: &HashMap<String, Details>,
) -> (String, String, Vec<(String, String)>) {
    let none = Details::default();
    let mut lines: Vec<(String, String)> = Vec::new();
    let mut push = |label: &str, value: String| lines.push((label.into(), value));
    match item {
        Item::Every => {
            let cards: Vec<_> = (every.iter())
                .filter(|i| i.kind.card())
                .map(|i| i.name.as_str())
                .collect();
            push("Counts", cards.join(", "));
            push(
                "Leaves out",
                "loopback, bridges, containers, tunnels".into(),
            );
            ("Every card".into(), "the default".into(), lines)
        }
        Item::One(name) => {
            let Some(i) = every.iter().find(|i| i.name == *name) else {
                return (name.clone(), String::new(), lines);
            };
            let d = details.get(name).unwrap_or(&none);
            let mut state = if i.up { "up" } else { "down" }.to_owned();
            if let Some(speed) = d.speed.filter(|_| i.up) {
                state += &if speed >= 1000 && speed % 1000 == 0 {
                    format!(", {} Gb/s", speed / 1000)
                } else {
                    format!(", {speed} Mb/s")
                };
            }
            if let Some(dbm) = d.signal {
                state += &format!(", {dbm:.0} dBm");
            }
            push("State", state);
            for (k, a) in d.v4.iter().enumerate() {
                push(if k == 0 { "IPv4" } else { "" }, a.clone());
            }
            // The global addresses before the link-local one, two at most.
            let mut v6: Vec<&String> = d.v6.iter().filter(|a| !a.starts_with("fe80")).collect();
            v6.extend(d.v6.iter().filter(|a| a.starts_with("fe80")));
            for (k, a) in v6.iter().take(2).enumerate() {
                push(if k == 0 { "IPv6" } else { "" }, (*a).clone());
            }
            if v6.len() > 2 {
                push("", format!("and {} more", v6.len() - 2));
            }
            if !d.mac.is_empty() && d.mac != "00:00:00:00:00:00" {
                push("MAC", d.mac.clone());
            }
            let mut mtu = d.mtu.clone();
            if let Some(driver) = &d.driver {
                mtu += &format!(", driver {driver}");
            }
            push("MTU", mtu);
            push("Since boot", since_boot(i.rx, i.tx));
            (name.clone(), i.kind.word().into(), lines)
        }
        Item::Group(kind) => {
            let members = members(item, every);
            let up = members.iter().filter(|i| i.up).count();
            for i in members.iter().take(4) {
                let d = details.get(&i.name).unwrap_or(&none);
                let address = d.v4.first().cloned().unwrap_or_else(|| "no IPv4".into());
                let state = if i.up { "" } else { ", down" };
                push(&i.name, format!("{address}{state}"));
            }
            if members.len() > 4 {
                push("", format!("and {} more", members.len() - 4));
            }
            let (rx, tx) = members
                .iter()
                .fold((0, 0), |(r, t), i| (r + i.rx, t + i.tx));
            push("Since boot", since_boot(rx, tx));
            let note = format!("{} of them, {up} up", members.len());
            (kind.group_name().into(), note, lines)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;
    use crate::icons::sets::IconSet;
    use crate::icons::symbols::drawn;
    use crate::panel::Orientation;
    use crate::testing::with_pen;
    use crate::widgets::Fit;

    fn interface(name: &str, kind: Kind, up: bool) -> Interface {
        Interface {
            name: name.into(),
            kind,
            up,
            rx: 1000,
            tx: 100,
        }
    }

    fn every() -> Vec<Interface> {
        vec![
            interface("lo", Kind::Loopback, true),
            interface("eno2", Kind::Wired, true),
            interface("br-1", Kind::Bridge, true),
            interface("wlan0", Kind::Wireless, false),
            interface("veth1", Kind::Container, true),
            interface("veth2", Kind::Container, true),
            interface("tailscale0", Kind::Tunnel, true),
        ]
    }

    fn names(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| (*s).to_owned()).collect()
    }

    #[test]
    fn names_with_no_card_behind_them_tell_their_kind() {
        // None of these is on the machine, so only their names tell.
        assert_eq!(Kind::of("lo"), Kind::Loopback);
        assert_eq!(Kind::of("vethtonish0"), Kind::Container);
        assert_eq!(Kind::of("wgtonish0"), Kind::Tunnel);
        assert_eq!(Kind::of("tonish0"), Kind::Other);
    }

    #[test]
    fn the_cards_come_first_the_groups_after_and_the_loopback_last() {
        let lines = items(&every());
        assert_eq!(
            lines,
            [
                Item::Every,
                Item::One("eno2".into()),
                Item::One("wlan0".into()),
                Item::One("tailscale0".into()),
                Item::Group(Kind::Bridge),
                Item::Group(Kind::Container),
                Item::One("lo".into()),
            ]
        );
        assert_eq!(members(&Item::Group(Kind::Container), &every()).len(), 2);
        assert_eq!(members(&Item::Every, &every()).len(), 2);
    }

    #[test]
    fn the_settings_count_every_card_or_the_names_and_kinds_they_list() {
        let all = every();
        let count = |adapters: &[String]| -> Vec<&str> {
            (all.iter())
                .filter(|i| counted(adapters, i))
                .map(|i| i.name.as_str())
                .collect()
        };
        assert_eq!(count(&[]), ["eno2", "wlan0"]);
        assert_eq!(
            count(&names(&["eno2", "containers"])),
            ["eno2", "veth1", "veth2"]
        );
    }

    #[test]
    fn a_pick_adds_or_takes_out_a_line_but_never_the_last_one() {
        let all = every();
        let pick = |adapters: &[&str], item: Item| picked(&names(adapters), &item, &all);
        // From every card, taking one out names the other.
        assert_eq!(pick(&[], Item::One("wlan0".into())), Some(names(&["eno2"])));
        assert_eq!(
            pick(&["eno2"], Item::Group(Kind::Container)),
            Some(names(&["eno2", "containers"]))
        );
        assert_eq!(
            pick(&["eno2", "containers"], Item::Group(Kind::Container)),
            Some(names(&["eno2"]))
        );
        assert_eq!(
            pick(&["eno2"], Item::One("eno2".into())),
            None,
            "the last one"
        );
        assert_eq!(pick(&["eno2"], Item::Every), Some(Vec::new()));
        assert_eq!(pick(&[], Item::Every), None, "every card already");
    }

    #[test]
    fn a_hover_says_an_interface_s_addresses_and_a_group_s_members() {
        let all = every();
        let mut details = HashMap::new();
        details.insert(
            "eno2".to_owned(),
            Details {
                v4: vec!["192.168.178.50/24".into()],
                v6: vec![
                    "fe80::1/64".into(),
                    "2003::1/128".into(),
                    "2003::2/64".into(),
                ],
                mac: "58:11:22:d0:91:19".into(),
                mtu: "1500".into(),
                speed: Some(1000),
                driver: Some("igc".into()),
                signal: None,
            },
        );
        let (title, note, lines) = tip(&Item::One("eno2".into()), &all, &details);
        assert_eq!((title.as_str(), note.as_str()), ("eno2", "Wired"));
        let line = |label: &str| {
            lines
                .iter()
                .find(|(l, _)| l == label)
                .map(|(_, v)| v.clone())
        };
        assert_eq!(line("State").as_deref(), Some("up, 1 Gb/s"));
        assert_eq!(line("IPv6").as_deref(), Some("2003::1/128"), "global first");
        assert_eq!(line("MTU").as_deref(), Some("1500, driver igc"));
        assert!(lines.iter().any(|(_, v)| v == "and 1 more"));
        let (title, note, lines) = tip(&Item::Group(Kind::Container), &all, &details);
        assert_eq!(
            (title.as_str(), note.as_str()),
            ("Containers", "2 of them, 2 up")
        );
        assert_eq!(lines[0], ("veth1".into(), "no IPv4".into()));
    }

    /// Each line's picture by its kind of interface, but for the line of
    /// every card, which stands for no one kind and has none.
    #[test]
    fn the_traffic_list_draws_each_kind_of_interface_as_its_symbol() {
        let net = with_pen(|pen| {
            let fit = Fit::new(Orientation::Horizontal, 28.0);
            Net::new(&Config::default().net, fit, 13.0, pen.fonts)
        });
        let reading = Reading {
            every: every(),
            ..Reading::default()
        };
        let rect = [Point::new(0.0, 0.0), Point::new(300.0, 306.0)];
        let ((), icons) = with_pen(|pen| {
            pen.icons.set = IconSet::GameIcons;
            drawn(|| net.draw_menu(&mut Scene::new(), pen, rect, None, 1.0, &reading))
        });
        assert!(icons.iter().all(|d| d.set == IconSet::GameIcons));
        let symbols: Vec<_> = icons.iter().map(|d| d.symbol).collect();
        let kinds = [
            Symbol::Wired,
            Symbol::Wifi(2),
            Symbol::Lock,
            Symbol::Bridge,
            Symbol::Container,
            Symbol::Loopback,
        ];
        assert_eq!(symbols, kinds);
        assert_eq!(Kind::Other.symbol(), Symbol::Virtual);
    }

    #[test]
    fn a_value_too_long_for_its_room_is_cut_short_with_an_ellipsis() {
        with_pen(|pen| {
            let face = Face::Of(Family::Sans);
            let long = "2003:e8:371d:d800:5508:b78e:39f4:5503/128";
            let room = pen.width_in(face, "2003:e8:371d:d800", 10.0);
            let cut = fitted(pen, face, long, 10.0, room);
            assert!(cut.ends_with('…') && cut.len() < long.len(), "{cut}");
            assert!(pen.width_in(face, &cut, 10.0) <= room);
            assert_eq!(fitted(pen, face, "eno2", 10.0, room), "eno2");
        });
    }

    /// However soft and far the shadow, and whichever way it falls, the
    /// open list's and that of the card beside it stay on the panel.
    #[test]
    fn the_list_s_shadow_and_its_card_s_stay_on_the_panel() {
        let net = with_pen(|pen| {
            let fit = Fit::new(Orientation::Horizontal, 28.0);
            Net::new(&Config::default().net, fit, 13.0, pen.fonts)
        });
        let reading = Reading {
            every: every(),
            ..Reading::default()
        };
        let rect = [Point::new(60.0, 60.0), Point::new(360.0, 366.0)];
        let (_, lines) = net.menu(rect, &reading.every);
        let [a, b] = lines[0].0;
        let pointer = Point::new((a.x + b.x) / 2.0, (a.y + b.y) / 2.0);
        for direction in [0.0, 90.0, 180.0, 270.0] {
            let mut scene = Scene::new();
            with_pen(|pen| {
                pen.shadow = crate::config::Shadow {
                    softness: 32.0,
                    distance: 16.0,
                    direction,
                    ..pen.shadow
                };
                net.draw_menu(&mut scene, pen, rect, Some(pointer), 1.0, &reading);
            });
            scene.shapes.retain(|s| s.soft() > 0.0);
            assert_eq!(
                scene.shapes.len(),
                2,
                "{direction}: the list's and the card's"
            );
            let spilled = crate::testing::spilled(&scene, rect);
            assert_eq!(spilled, None, "{direction}");
        }
    }

    #[test]
    fn a_press_on_a_line_picks_it_and_one_beside_the_list_closes_it() {
        let net = with_pen(|pen| {
            let fit = Fit::new(Orientation::Horizontal, 28.0);
            Net::new(&Config::default().net, fit, 13.0, pen.fonts)
        });
        let rect = [Point::new(0.0, 0.0), Point::new(300.0, 306.0)];
        let all = every();
        let (_, lines) = net.menu(rect, &all);
        let [a, b] = lines
            .iter()
            .find(|(_, i)| *i == Item::One("wlan0".into()))
            .unwrap()
            .0;
        let middle = Point::new((a.x + b.x) / 2.0, (a.y + b.y) / 2.0);
        assert_eq!(
            net.press_menu(middle, rect, &all),
            Pressed::Change(vec![("net.adapters", Value::List(names(&["eno2"])))])
        );
        assert!(net.menu_pressable(middle, rect, &all));
        open();
        assert_eq!(
            net.press_menu(Point::new(5.0, 290.0), rect, &all),
            Pressed::Redraw
        );
        assert!(!is_open());
    }
}
