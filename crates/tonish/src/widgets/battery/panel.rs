//! The battery's panel, the user's pick of the sketches: under the band,
//! the level as a meter with the charge limit marked; the last day as a
//! graph, where UPower keeps the battery's history; the state, the power
//! drawn, the battery's health and its limit; the power mode as three
//! stops, which switch it; and the other devices' batteries.

use renderer::{Point, RoundedRect, Scene};

use super::upower::{self, Battery, DAY, Device, POINTS, State};
use super::{missing_words, words};
use crate::fonts::Family;
use crate::icons::symbols::Symbol;
use crate::sync;
use crate::units::percent;
use crate::widgets::graph::{self, Graph, Series, Under};
use crate::widgets::powermode::{self, Mode};
use crate::widgets::sheet::{self, PAD, SPACE, Sheet};
use crate::widgets::{Pen, grown};

/// The panel at the shipped size: as wide as the power mode's, which also
/// has a band without figures; where the level's tile starts, under the
/// band's one line, and its height, with the meter's middle down it, its
/// thickness, and how far the limit's mark reaches past it either way.
pub(super) const WIDTH: f32 = sheet::WIDTH;
const TOP: f32 = 56.0;
const LEVEL: f32 = 56.0;
const METER_AT: f32 = 38.0;
const METER: f32 = 8.0;
const MARK_OVER: f32 = 3.5;
/// The graph's frame, and the room under it for its times and the line
/// under them, which the graph writes there.
const GRAPH: f32 = 76.0;
const GRAPH_UNDER: f32 = 32.0;
/// A row's height, and the room inside a tile of rows over the first and
/// under the last.
const ROW: f32 = 22.0;
const ROWS_PAD: f32 = 6.0;
/// The power mode's tile: its height, and each stop's chip, the room
/// between two, and its symbol.
const MODE_H: f32 = 40.0;
const STOP: (f32, f32) = (32.0, 26.0);
const STOP_GAP: f32 = 4.0;
const STOP_SYMBOL: f32 = 14.0;
/// A tile's title over its rows, a device's symbol, and under the last
/// tile.
const TITLE: f32 = 30.0;
const DEVICE_SYMBOL: f32 = 13.0;
const FOOT: f32 = 16.0;
/// The graph's scale, as shares of its height, which is the level.
const MARKS: [(f32, &str); 2] = [(0.5, "50%"), (1.0, "100%")];

/// The panel at the shipped size, which both draws it and finds what a
/// press is on, so that the two can't drift apart. Each part is from its
/// top down to its bottom, where the panel has it.
pub(super) struct Layout {
    level: (f32, f32),
    pub graph: Option<(f32, f32)>,
    rows: (f32, f32),
    pub mode: Option<(f32, f32)>,
    pub devices: Option<(f32, f32)>,
    pub bottom: f32,
}

impl Layout {
    pub(super) fn of(b: &Battery) -> Self {
        let level = (TOP, TOP + LEVEL);
        let mut above = level.1;
        let mut next = |h: f32| {
            let part = (above + SPACE, above + SPACE + h);
            above = part.1;
            part
        };
        let graph = b.history.is_some().then(|| next(GRAPH + GRAPH_UNDER));
        let rows = next(2.0 * ROWS_PAD + rows(b).len() as f32 * ROW);
        let mode = powermode::offered().map(|_| next(MODE_H));
        let devices = (!b.devices.is_empty()).then(|| next(TITLE + b.devices.len() as f32 * ROW));
        Layout {
            level,
            graph,
            rows,
            mode,
            devices,
            bottom: above + FOOT,
        }
    }

    /// The power mode's stop at `(x, y)` on the layout, where it has one.
    fn stop(&self, (x, y): (f32, f32)) -> Option<Mode> {
        let (top, _) = self.mode?;
        Mode::ALL.into_iter().enumerate().find_map(|(i, mode)| {
            let [x0, y0, x1, y1] = stop_rect(top, i);
            ((x0..x1).contains(&x) && (y0..y1).contains(&y)).then_some(mode)
        })
    }
}

/// Stop `i`'s chip on the power mode's tile whose top is `top`, on the
/// layout: its left, top, right and bottom, the last at the tile's right.
pub(super) fn stop_rect(top: f32, i: usize) -> [f32; 4] {
    let right = WIDTH - sheet::INSET - PAD + 4.0;
    let from_right = (Mode::ALL.len() - i) as f32;
    let x1 = right - (from_right - 1.0) * (STOP.0 + STOP_GAP);
    let y0 = top + (MODE_H - STOP.1) / 2.0;
    [x1 - STOP.0, y0, x1, y0 + STOP.1]
}

/// The rows under the graph, each its name and value: the state, the power
/// drawn, and where UPower knows them, the battery's health, its cycles
/// and its limit.
pub(super) fn rows(b: &Battery) -> Vec<(&'static str, String)> {
    let mut rows = vec![("State", b.state.words().to_owned())];
    if b.rate > 0.0 {
        let which = match b.state {
            State::Charging => "Power taken",
            _ => "Power drawn",
        };
        rows.push((which, format!("{:.1} W", b.rate)));
    }
    if let Some(capacity) = b.capacity {
        rows.push(("Health", format!("{capacity:.0}% of new")));
    }
    if let Some(cycles) = b.cycles {
        rows.push(("Cycles", cycles.to_string()));
    }
    if let Some(l) = b.limit {
        let limit = if l.on {
            format!("{}–{}%", l.start, l.end)
        } else {
            "Off".to_owned()
        };
        rows.push(("Charge limit", limit));
    }
    rows
}

/// The power mode's stop under `at` on the panel whose top left corner is
/// `p0`, at the bar's text `size`.
pub(super) fn hit(b: &Battery, at: Point, p0: Point, size: f32) -> Option<Mode> {
    let g = grown(size, 1.0);
    let local = ((at.x - p0.x) / g, (at.y - p0.y) / g);
    let mode = Layout::of(b).stop(local)?;
    powermode::unswitched(Some(mode)).is_none().then_some(mode)
}

/// Switches the power mode to `mode`, as `tonish msg powermode` does, on a
/// thread, waiting no longer than a message would.
pub(super) fn switch(mode: Mode) {
    sync::spawn("battery act", "switching the power mode", move || {
        let _ = powermode::switch(Some(mode), std::time::Duration::from_secs(2));
    });
}

/// The panel on the card whose top left corner is `p0`, at the bar's text
/// `size`, faded in by `fade`, its graph's column under `pointer` lit.
pub(super) fn draw(
    scene: &mut Scene,
    p0: Point,
    size: f32,
    fade: f32,
    pointer: Option<Point>,
    pen: &mut Pen,
) {
    let mut s = Sheet::new(scene, pen, p0, size, fade).wide(WIDTH);
    let (face, big) = (Family::Sans.into(), s.g(sheet::PAIR_BIG));
    let b = match upower::battery() {
        Some(Ok(b)) => b,
        other => {
            let why = match &other {
                Some(Err(m)) => missing_words(m),
                _ => "Looking for UPower…",
            };
            s.band((Symbol::BatteryOff, "Battery", Some(why)), &[], face, big);
            return;
        }
    };
    let charging = b.state == State::Charging;
    let symbol = if charging {
        Symbol::Bolt
    } else {
        Symbol::Battery
    };
    s.band((symbol, "Battery", None), &[], face, big);
    let ink = s.ink(0.5);
    s.band_line(&words(&b), ink);
    let l = Layout::of(&b);
    let (left, right) = (s.left(), s.right());
    let accent = s.pen.theme.primary;

    let (top, bottom) = l.level;
    s.tile(left, right, top, bottom);
    let limit = b.limit.filter(|l| l.on);
    let note = limit.map_or_else(String::new, |l| format!("Limit {}%", l.end));
    s.tile_title(left, right, top, "Level", &note);
    let pad = s.g(PAD);
    let middle = s.p0.y + s.g(top + METER_AT);
    let half = s.g(METER) / 2.0;
    let room = [
        Point::new(left + pad, middle - half),
        Point::new(right - pad, middle + half),
    ];
    let (track, fill) = (s.ink(0.08), s.faded(accent));
    sheet::draw_meter(s.scene, room, Some(b.percentage / 100.0), track, fill);
    if let Some(l) = limit {
        let x = room[0].x + (room[1].x - room[0].x) * l.end as f32 / 100.0;
        let over = s.g(MARK_OVER);
        let color = s.ink(0.75);
        s.scene.push(RoundedRect {
            p0: Point::new(x - 1.0, middle - half - over),
            p1: Point::new(x + 1.0, middle + half + over),
            radii: [1.0; 4],
            color,
        });
    }

    if let Some((top, _)) = l.graph {
        draw_day(&mut s, top, &b, pointer);
    }

    let (top, bottom) = l.rows;
    s.tile(left, right, top, bottom);
    for (k, (name, value)) in rows(&b).iter().enumerate() {
        let y = top + ROWS_PAD + (k as f32 + 0.5) * ROW;
        s.cell([left + pad, right - pad], y, name, value, None);
    }

    if let Some((top, bottom)) = l.mode {
        s.tile(left, right, top, bottom);
        s.cell_name(left + pad, (top + bottom) / 2.0, "Power mode");
        draw_stops(&mut s, top, pointer);
    }

    if let Some((top, bottom)) = l.devices {
        s.tile(left, right, top, bottom);
        s.tile_title(left, right, top, "Devices", "");
        for (k, d) in b.devices.iter().enumerate() {
            draw_device(&mut s, top + TITLE + (k as f32 + 0.5) * ROW, d);
        }
    }
}

/// The last day's level on a graph from `top` down, its readout under it:
/// the level of the column under the pointer, or else the level now.
fn draw_day(s: &mut Sheet, top: f32, b: &Battery, pointer: Option<Point>) {
    let now = s.pen.now.timestamp().as_second();
    let history = upower::history().unwrap_or_default();
    let series = columns(&history.points, now);
    let frame = [
        Point::new(s.left(), s.p0.y + s.g(top)),
        Point::new(s.right(), s.p0.y + s.g(top + GRAPH)),
    ];
    let accent = s.pen.theme.primary;
    let graph = Graph {
        frame,
        series: Series::Single(&series),
        marks: &MARKS,
        under: Under::Times {
            span: DAY as f32,
            ago: 0.0,
        },
        colors: [accent; 2],
        shift: None,
        wash: true,
        // The day counted as all the readings there are, so that each
        // column is one of its half hours.
        taken: series.len() as u64,
        view: None,
    };
    let lit = graph.draw(s, pointer);
    let said = if lit.is_some() {
        "Then"
    } else {
        "Last 24 hours"
    };
    let level = match lit {
        Some(readings) => (series[readings].iter().flatten()).fold(0.0, |a: f32, &b| a.max(b)),
        None => b.percentage / 100.0,
    };
    let value = [(percent(level), accent)];
    graph::readout(s, frame, said, &[], &value, Family::Sans.into(), false);
}

/// The day before `now`, in seconds since the epoch, as [`POINTS`]
/// columns of its levels, from 0 to 1, the oldest first: each the last
/// point UPower kept in its while, none where it kept none.
fn columns(points: &[(u32, f32)], now: i64) -> Vec<Option<f32>> {
    let (n, day) = (POINTS as i64, i64::from(DAY));
    let mut columns = vec![None; POINTS as usize];
    for &(at, level) in points {
        let back = now - i64::from(at);
        if !(0..day).contains(&back) {
            continue;
        }
        let k = n - 1 - back * n / day;
        columns[k as usize] = Some(level / 100.0);
    }
    columns
}

/// The power mode's stops on its tile from `top` down: each mode's symbol
/// on a chip, the active one in its mode's colour, and those that can't be
/// set now faint and struck through.
fn draw_stops(s: &mut Sheet, top: f32, pointer: Option<Point>) {
    let Some((offered, active)) = powermode::offered() else {
        return;
    };
    let local = pointer.map(|at| ((at.x - s.p0.x) / s.g(1.0), (at.y - s.p0.y) / s.g(1.0)));
    for (i, mode) in Mode::ALL.into_iter().enumerate() {
        let [x0, y0, x1, y1] = stop_rect(top, i);
        let (p0, p1) = (
            Point::new(s.p0.x + s.g(x0), s.p0.y + s.g(y0)),
            Point::new(s.p0.x + s.g(x1), s.p0.y + s.g(y1)),
        );
        let on = active == Some(mode);
        let open = offered.contains(&mode) && powermode::unswitched(Some(mode)).is_none();
        let lit =
            open && local.is_some_and(|(x, y)| (x0..x1).contains(&x) && (y0..y1).contains(&y));
        let color = powermode::mode_color(s.pen.theme, mode);
        let chip = match (on, lit) {
            (true, _) => s.faded(color.faded(0.18)),
            (false, true) => s.ink(0.08),
            (false, false) => s.ink(0.0),
        };
        s.scene.push(RoundedRect {
            p0,
            p1,
            radii: [s.g(7.0); 4],
            color: chip,
        });
        let centre = Point::new((p0.x + p1.x) / 2.0, (p0.y + p1.y) / 2.0);
        let (symbol, ink) = match (on, open) {
            (true, _) => (mode.symbol(), s.faded(color)),
            (false, true) => (mode.symbol(), s.ink(0.55)),
            (false, false) => (mode.struck(), s.ink(0.3)),
        };
        let side = s.g(STOP_SYMBOL);
        s.pen.icon(s.scene, symbol, centre, side, ink);
    }
}

/// A device's row on line `y`: the symbol of its kind, its model, or its
/// kind's name where it has none, and its level.
fn draw_device(s: &mut Sheet, y: f32, d: &Device) {
    let pad = s.g(PAD);
    let (left, right) = (s.left() + pad, s.right() - pad);
    let (symbol, kind) = kind(d.kind);
    let size = s.g(sheet::ROW);
    let middle = s.pen.capitals(s.p0.y + s.g(y), size);
    let side = s.g(DEVICE_SYMBOL);
    let ink = s.ink(0.6);
    s.pen.icon(
        s.scene,
        symbol,
        Point::new(left + side / 2.0, middle),
        side,
        ink,
    );
    let name = if d.model.is_empty() { kind } else { &d.model };
    let x = left + side + s.g(8.0);
    s.cell([x, right], y, name, &percent(d.percentage / 100.0), None);
}

/// The symbol and the name of a device of UPower's `Type` `kind`.
fn kind(kind: u32) -> (Symbol, &'static str) {
    match kind {
        5 => (Symbol::Mouse, "Mouse"),
        6 => (Symbol::Keyboard, "Keyboard"),
        8 => (Symbol::Phone, "Phone"),
        10 => (Symbol::Mouse, "Tablet"),
        12 => (Symbol::Gamepad, "Controller"),
        13 => (Symbol::Mouse, "Pen"),
        14 => (Symbol::Mouse, "Touchpad"),
        17 => (Symbol::Headphones, "Headset"),
        18 => (Symbol::Speaker(2), "Speakers"),
        19 => (Symbol::Headphones, "Headphones"),
        _ => (Symbol::Battery, "Device"),
    }
}
