//! The blocks, each drawn whole across its group rather than as a row of a
//! label and a control: the About area's build, its figures as tiles, each
//! over a graph of its past as the widgets' panels draw theirs, and the
//! memory in its parts, and the game mode's state.

use std::time::Instant;

use renderer::{Circle, Point, Rgba, RoundedRect, Shape, Window};

use super::areas::{Board, Control};
use super::draw::Card;
use super::layout::{Hit, Placed, contains, rect};
use super::*;
use crate::about::{self, Readings, Sample};
use crate::fonts::{Face, Family, SHIPPED};
use crate::widgets::Align;
use crate::widgets::graph::{self, Graph, Series, Under, Zoom};
use crate::widgets::sheet::Sheet;

impl Settings {
    pub(super) fn draw_board(&mut self, card: &mut Card, p: &Placed, b: Board, now: Instant) {
        let k = self.m.small() / 10.5;
        let (x0, x1) = (p.group[0].x + self.m.inset(), p.group[1].x - self.m.inset());
        let y0 = p.top() + 2.0;
        let r = rect(x0, y0, x1, y0 + b.height(self.m, x1 - x0));
        let m = self.m;
        let family = self
            .measured
            .as_ref()
            .map_or("sans-serif", |(f, ..)| f.as_str());
        let bold = crate::fonts::pattern(family, 800);
        match b {
            Board::Build => build(card, r, k, m, &bold),
            Board::Now => self.draw_now(card, p, k, now),
            Board::Memory => {
                let lit = match self.hovered {
                    Some(Hit::MemPart(i)) => Some(i),
                    _ => None,
                };
                memory(card, r, k, &bold, lit, self.mem_scroll)
            }
            Board::Gamemode => gamemode(card, r, m),
        }
    }
}

// ── The game mode ────────────────────────────────────────────────────────────

/// What the game mode's block says, a line each, and whether in the alert's
/// colour.
fn gamemode_lines() -> Vec<(String, bool)> {
    use crate::gamemode::{self, By};
    let state = match gamemode::by() {
        None => "Off".to_owned(),
        Some(By::User) => "On until it is turned off".to_owned(),
        Some(By::Games) => match gamemode::game() {
            Some(game) => format!("On for {game} under GameMode, until it ends"),
            None => "On for a game under GameMode, until it ends".to_owned(),
        },
    };
    let mut lines = vec![(state, false)];
    let refused = gamemode::refused();
    if !refused.is_empty() {
        lines.push((format!("Hyprland refused {}", refused.join(", ")), true));
    }
    lines
}

pub(super) fn gamemode_height(m: Metrics) -> f32 {
    gamemode_lines().len() as f32 * m.about_line()
}

/// A dot in the accent while it is on, before who turned it on.
fn gamemode(card: &mut Card, [a, _]: [Point; 2], m: Metrics) {
    let on = crate::gamemode::on();
    let line = m.about_line();
    let r = 3.0 * m.about_size() / 11.5;
    let dot = if on { card.accent(1.0) } else { card.ink(0.3) };
    card.scene.push(Circle {
        center: card.at(a.x + r, a.y + line / 2.0),
        r,
        color: dot,
    });
    let alert = card.pen.theme.alert.alpha(card.fade);
    for (i, (text, alerts)) in gamemode_lines().iter().enumerate() {
        let at = card.at(a.x + 4.0 * r, a.y + (i as f32 + 0.5) * line);
        let ink = if *alerts { alert } else { card.ink(0.7) };
        card.write(text, at, Align::Start, m.about_size(), ink);
    }
}

// ── The build ────────────────────────────────────────────────────────────────

/// A pill with `text` in it, whose left end is at `x` and middle at `y`.
/// Returns its right end.
fn chip(card: &mut Card, text: &str, (x, y): (f32, f32), k: f32, fill: Rgba, ink: Rgba) -> f32 {
    let size = 10.0 * k;
    let w = card.pen.width(text, size) + 14.0 * k;
    let h = 18.0 * k;
    card.fill(rect(x, y - h / 2.0, x + w, y + h / 2.0), h / 2.0, fill);
    card.write(text, card.at(x + w / 2.0, y), Align::Middle, size, ink);
    x + w
}

/// The repository the commit is in, where its mark points.
const REPOSITORY: &str = "github.com/tonigineer/tonish";

fn build(card: &mut Card, [a, b]: [Point; 2], k: f32, m: Metrics, bold: &str) {
    let (t, fade) = (card.pen.theme.clone(), card.fade);
    let accent = t.primary.alpha(fade);
    // tonish's mark, the ring the bar shows, on a badge of the accent.
    let side = 44.0 * k;
    let badge = rect(a.x, a.y + 2.0 * k, a.x + side, a.y + 2.0 * k + side);
    card.fill(badge, 12.0 * k, t.primary.alpha(0.14 * fade));
    let middle = card.at(a.x + side / 2.0, a.y + 2.0 * k + side / 2.0);
    let ring = Circle {
        center: middle,
        r: 11.0 * k,
        color: accent,
    };
    card.scene.push(ring.outline(2.6 * k, accent));
    card.scene.push(Circle {
        center: middle,
        r: 3.6 * k,
        color: accent,
    });
    let x = a.x + side + 14.0 * k;
    let name_size = m.label() * 2.0;
    let name_y = a.y + 16.0 * k;
    let ink = card.ink(0.96);
    let at = card.at(x, name_y);
    card.pen.write_in(
        Face::Named(bold),
        card.scene,
        "tonish",
        at,
        Align::Start,
        name_size,
        ink,
    );
    let w = card.pen.width_in(Face::Named(bold), "tonish", name_size);
    let version = about::version();
    let vsize = m.label() * 1.1;
    let at = card.at(x + w + 9.0 * k, name_y + 2.0 * k);
    card.pen.write_in(
        Face::Named(bold),
        card.scene,
        &version,
        at,
        Align::Start,
        vsize,
        accent,
    );
    let vw = card.pen.width_in(Face::Named(bold), &version, vsize);
    let profile = if env!("TONISH_PROFILE") == "release" {
        "release"
    } else {
        "debug"
    };
    let px = x + w + vw + 18.0 * k;
    chip(
        card,
        profile,
        (px, name_y + 2.0 * k),
        k,
        card.ink(0.07),
        card.ink(0.7),
    );
    let monitors = match about::figures().monitors.len() {
        0 => "no monitor".to_owned(),
        1 => "1 monitor".to_owned(),
        n => format!("{n} monitors"),
    };
    let running = format!("running {} on {monitors}", about::running_for());
    let at = card.at(x, a.y + 37.0 * k);
    card.write(&running, at, Align::Start, 10.0 * k, card.ink(0.5));

    let y = a.y + 72.0 * k;
    let h = 24.0 * k;
    let (hash, dirty) = about::commit_hash();
    let size = 10.0 * k;
    let mark = 13.0 * k;
    let hash = if hash.is_empty() { "no commit" } else { hash };
    let hw = card.pen.width(hash, size);
    let changes = "changes";
    let cw = if dirty {
        card.pen.width(changes, size) + 18.0 * k
    } else {
        0.0
    };
    let pill_w = 10.0 * k + mark + 8.0 * k + hw + cw + 12.0 * k;
    let pill = rect(a.x, y - h / 2.0, a.x + pill_w, y + h / 2.0);
    card.fill(pill, h / 2.0, card.ink(0.06));
    let mark_at = Point::new(card.p0.x + a.x + 10.0 * k, card.p0.y + y - mark / 2.0);
    let ink = card.ink(0.8);
    if let Some(pixmap) = github_mark(mark, card.pen.scale, ink) {
        card.scene
            .push(renderer::Bitmap::new(pixmap, mark_at, card.pen.scale, 1.0));
    }
    let tx = a.x + 10.0 * k + mark + 8.0 * k;
    card.write(hash, card.at(tx, y), Align::Start, size, card.ink(0.85));
    if dirty {
        let dx = tx + hw + 9.0 * k;
        card.scene.push(Circle {
            center: card.at(dx, y),
            r: 3.0 * k,
            color: accent,
        });
        let at = card.at(dx + 7.0 * k, y);
        card.write(changes, at, Align::Start, size, t.primary.alpha(0.9 * fade));
    }
    let built = format!("built {}", about::built());
    let bw = card.pen.width(&built, size) + 24.0 * k;
    let bx = a.x + pill_w + 8.0 * k;
    card.fill(
        rect(bx, y - h / 2.0, bx + bw, y + h / 2.0),
        h / 2.0,
        card.ink(0.04),
    );
    card.write(
        &built,
        card.at(bx + 12.0 * k, y),
        Align::Start,
        size,
        card.ink(0.55),
    );
    let rw = card.pen.width(REPOSITORY, 9.5 * k);
    if bx + bw + 16.0 * k + rw <= b.x {
        let at = card.at(b.x, y);
        card.write(REPOSITORY, at, Align::End, 9.5 * k, card.ink(0.35));
    }
}

/// GitHub's mark, `side` logical pixels square at `scale`, in `color`,
/// drawn once for each size and colour.
fn github_mark(side: f32, scale: f32, color: Rgba) -> Option<std::sync::Arc<renderer::Pixmap>> {
    use std::sync::{Arc, Mutex};
    type Drawn = Vec<((u32, [u8; 4]), Arc<renderer::Pixmap>)>;
    static DRAWN: Mutex<Drawn> = Mutex::new(Vec::new());
    // Octicons' mark-github, MIT-licensed, on a 16 by 16 view.
    const PATH: &str = "M8 0C3.58 0 0 3.58 0 8c0 3.54 2.29 6.53 5.47 7.59.4.07.55-.17.55-.38 0-.19-.01-.82-.01-1.49-2.01.37-2.53-.49-2.69-.94-.09-.23-.48-.94-.82-1.13-.28-.15-.68-.52-.01-.53.63-.01 1.08.58 1.23.82.72 1.21 1.87.87 2.33.66.07-.52.28-.87.51-1.07-1.78-.2-3.64-.89-3.64-3.95 0-.87.31-1.59.82-2.15-.08-.2-.36-1.02.08-2.12 0 0 .67-.21 2.2.82.64-.18 1.32-.27 2-.27.68 0 1.36.09 2 .27 1.53-1.04 2.2-.82 2.2-.82.44 1.1.16 1.92.08 2.12.51.56.82 1.27.82 2.15 0 3.07-1.87 3.75-3.65 3.95.29.25.54.73.54 1.48 0 1.07-.01 1.93-.01 2.2 0 .21.15.46.55.38A8.013 8.013 0 0016 8c0-4.42-3.58-8-8-8z";
    let px = (side * scale).round().max(4.0) as u32;
    let key = (px, [color.r, color.g, color.b, color.a]);
    let mut drawn = crate::sync::lock(&DRAWN);
    if let Some((_, p)) = drawn.iter().find(|(k, _)| *k == key) {
        return Some(p.clone());
    }
    let svg = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16"><path fill="#{:02x}{:02x}{:02x}" fill-opacity="{:.3}" d="{PATH}"/></svg>"##,
        color.r,
        color.g,
        color.b,
        color.a as f32 / 255.0
    );
    let rgba = crate::icons::svg(svg.as_bytes(), px)?;
    let p = renderer::Pixmap::new((px as usize, px as usize), rgba);
    drawn.push((key, p.clone()));
    Some(p)
}

// ── The figures ──────────────────────────────────────────────────────────────

/// A tile of the Now block, before scaling by `k`: its height, the room
/// it keeps inside its sides, how far down its graph's frame starts, under
/// its name, its number and the line under them, and the room under the
/// frame, which the graph's times and the line under them take. And the
/// room between two tiles.
const TILE: f32 = 160.0;
const TILE_PAD: f32 = 11.0;
const TILE_HEAD: f32 = 64.0;
const TILE_FOOT: f32 = 36.0;
const TILE_GAP: f32 = 8.0;
/// The narrowest a tile is beside another, before scaling by `k`. In a
/// narrower one the scale's marks would leave the graph too few columns to
/// tell a minute's moments apart, so the tiles lie one under the other.
const TILE_LEAST: f32 = 240.0;
/// The seconds a plot opens with: the last minute, as the system's panel's
/// graph does as shipped.
const OPENING: f32 = 60.0;

/// A figure's past, as the graph on its tile shows it.
#[derive(Clone, Copy)]
struct Plot {
    pick: fn(&Sample) -> f32,
    /// The least the top of its scale is, in the figure's unit: at rest
    /// the figure's noise would fill the graph otherwise.
    least: f32,
    /// How many places its values are written to, and their unit.
    places: usize,
    unit: &'static str,
}

impl Plot {
    fn write(&self, value: f32) -> String {
        let places = self.places;
        format!("{value:.places$}")
    }
}

/// The figures' plots, in the order of their tiles and their zooms: frames
/// a second and frame time.
const PLOTS: [Plot; 2] = [
    Plot {
        pick: |s| s.fps,
        least: 50.0,
        places: 0,
        unit: "fps",
    },
    Plot {
        pick: |s| s.frame_ms,
        least: 1.0,
        places: 2,
        unit: "ms",
    },
];

/// The plots' zooms, each figure's its own, in the order of [`PLOTS`].
#[derive(Debug)]
pub(super) struct Plots(pub(super) [Zoom; PLOTS.len()]);

impl Default for Plots {
    fn default() -> Self {
        let every = about::EVERY.as_secs_f32();
        let opening = (OPENING / every).round() as usize;
        Self(PLOTS.map(|_| Zoom::new("about", opening, every, about::KEPT)))
    }
}

impl Plots {
    /// Back to the span they open with, following now, as a panel's graph
    /// is once its panel has closed.
    pub(super) fn reset(&mut self) {
        self.0.iter_mut().for_each(Zoom::reset);
    }

    pub(super) fn moving(&self) -> bool {
        self.0.iter().any(Zoom::moving)
    }

    /// Whether any follows now, whose columns then slide as time passes.
    pub(super) fn following(&self) -> bool {
        self.0.iter().any(Zoom::following)
    }
}

/// How many of the Now block's tiles lie side by side in a block `width`
/// wide.
fn tiles_across(width: f32, k: f32) -> usize {
    if (width - TILE_GAP * k) / 2.0 >= TILE_LEAST * k {
        2
    } else {
        1
    }
}

/// The Now block's height, `width` wide.
pub(super) fn now_height(width: f32, k: f32) -> f32 {
    let rows = PLOTS.len().div_ceil(tiles_across(width, k)) as f32;
    (rows * TILE + (rows - 1.0) * TILE_GAP + 4.0) * k
}

/// The Now block's tiles in row `p`, in the order of [`PLOTS`]: side by
/// side, or one under the other in a narrow block.
fn tiles(p: &Placed) -> [[Point; 2]; PLOTS.len()] {
    // As `draw_board` places the block.
    let k = p.m.small() / 10.5;
    let (x0, x1) = (p.group[0].x + p.m.inset(), p.group[1].x - p.m.inset());
    let y0 = p.top() + 2.0;
    let across = tiles_across(x1 - x0, k);
    let gap = TILE_GAP * k;
    let w = (x1 - x0 - gap * (across - 1) as f32) / across as f32;
    let h = TILE * k;
    std::array::from_fn(|i| {
        let x = x0 + (i % across) as f32 * (w + gap);
        let y = y0 + (i / across) as f32 * (h + gap);
        rect(x, y, x + w, y + h)
    })
}

/// The frame of the graph on `tile`, which the drawing, the pointer and
/// the wheel all take from here, so that they agree on where it is.
fn plot_frame([a, b]: [Point; 2], k: f32) -> [Point; 2] {
    let pad = TILE_PAD * k;
    rect(
        a.x + pad,
        a.y + TILE_HEAD * k,
        b.x - pad,
        b.y - TILE_FOOT * k,
    )
}

/// Each plot's frame in row `p`, in the order of [`PLOTS`].
pub(super) fn plot_frames(p: &Placed) -> [[Point; 2]; PLOTS.len()] {
    let k = p.m.small() / 10.5;
    tiles(p).map(|tile| plot_frame(tile, k))
}

/// What a tile says over its graph.
struct Tile<'a> {
    label: &'a str,
    value: String,
    unit: &'a str,
    under: String,
}

impl Settings {
    /// The plot whose Live button is at `local` in row `p`: the button
    /// shows only on a plot that no longer follows now, which the window,
    /// not the row, knows.
    pub(super) fn live_at(&self, p: &Placed, local: (f32, f32)) -> Option<usize> {
        if !matches!(p.row.control, Control::Board(Board::Now)) {
            return None;
        }
        let size = p.m.small() / 10.5 * SHIPPED;
        (plot_frames(p).into_iter().enumerate()).find_map(|(i, frame)| {
            let button = graph::live_button(frame, size);
            (!self.plots.0[i].following() && contains(button, local)).then_some(i)
        })
    }

    fn draw_now(&mut self, card: &mut Card, p: &Placed, k: f32, now: Instant) {
        let f = about::figures();
        // NVIDIA's renderer names end in the bus and the instruction set after
        // slashes, and Mesa's in the driver, LLVM and DRM versions in brackets,
        // none of which a tile has room for.
        let gpu = (f.gpu.as_deref()).map(|g| g.split(['/', '(']).next().unwrap_or(g).trim());
        let on = match (f.fps, f.on, gpu) {
            (0, _, Some(g)) => format!("idle · {g}"),
            (0, _, None) => "idle · no GPU".into(),
            (_, "GPU", Some(g)) => format!("on the GPU · {g}"),
            _ => "on the CPU".into(),
        };
        let [fps, frame] = PLOTS;
        let heads = [
            Tile {
                label: "FRAMES A SECOND",
                value: fps.write(f.fps as f32),
                unit: fps.unit,
                under: on,
            },
            Tile {
                label: "FRAME TIME",
                value: if f.fps == 0 {
                    "–".into()
                } else {
                    frame.write(f.frame_ms as f32)
                },
                unit: if f.fps == 0 { "" } else { frame.unit },
                under: if f.fps == 0 {
                    "nothing drawn".into()
                } else {
                    format!("at most {} {}", frame.write(f.max_ms as f32), frame.unit)
                },
            },
        ];
        let readings = about::readings();
        let pointer = match self.hovered {
            Some(Hit::Plot(_)) => self.pointer.map(|(x, y)| Point::new(x, y)),
            _ => None,
        };
        self.plotted = true;
        let frames = plot_frames(p);
        for (i, (tile, r)) in heads.iter().zip(tiles(p)).enumerate() {
            draw_head(card, r, tile, k);
            let plot = (PLOTS[i], &mut self.plots.0[i]);
            draw_plot(card, frames[i], k, plot, &readings, (pointer, now));
        }
    }
}

fn draw_head(card: &mut Card, r: [Point; 2], tile: &Tile, k: f32) {
    let [a, b] = r;
    card.fill(r, 10.0 * k, card.ink(0.045));
    let pad = TILE_PAD * k;
    let x = a.x + pad;
    let label = card.at(x, a.y + 14.0 * k);
    card.write(tile.label, label, Align::Start, 8.5 * k, card.ink(0.45));
    let big = 19.0 * k;
    let at = card.at(x, a.y + 35.0 * k);
    card.write(&tile.value, at, Align::Start, big, card.ink(0.95));
    if !tile.unit.is_empty() {
        let w = card.pen.width(&tile.value, big);
        let at = card.at(x + w + 5.0 * k, a.y + 37.0 * k);
        card.write(tile.unit, at, Align::Start, 10.0 * k, card.ink(0.5));
    }
    let size = 9.5 * k;
    let room = b.x - a.x - 2.0 * pad;
    let under = card.pen.fit_in(Family::Sans, &tile.under, room, size);
    let at = card.at(x, a.y + 54.0 * k);
    card.write(&under, at, Align::Start, size, card.ink(0.5));
}

/// `plot`'s graph on `frame`, as the system's panel draws its own: the
/// window its `zoom` shows of `readings` at `now`, sliding along while it
/// follows now, with the column under `pointer` lit, and the line under it.
fn draw_plot(
    card: &mut Card,
    frame: [Point; 2],
    k: f32,
    (plot, zoom): (Plot, &mut Zoom),
    readings: &Readings,
    (pointer, now): (Option<Point>, Instant),
) {
    let every = about::EVERY.as_secs_f32();
    let shift = readings.at.map_or(1.0, |at| {
        (now.saturating_duration_since(at).as_secs_f32() / every).clamp(0.0, 1.0)
    });
    let span = zoom.window(now);
    let (taken, n) = (readings.taken, span.places);
    let end = span.end.of(taken);
    // The sample sliding out of the graph too, as the newest slides in.
    let values: Vec<Option<f32>> = (graph::window(&readings.kept, taken, n + 1, end).iter())
        .map(|s| s.as_ref().map(plot.pick))
        .collect();
    let highest = |values: &[Option<f32>]| values.iter().flatten().copied().fold(0.0, f32::max);
    // Of the samples the window shows, without the one sliding out, so
    // that the scale holds still for as long as they do.
    let top = graph::ceiling(highest(&values[1..]), plot.least);
    let shares: Vec<Option<f32>> = values.iter().map(|v| v.map(|v| v / top)).collect();
    let labels = [top / 2.0, top].map(|v| v.to_string());
    let marks = [(0.0, "0"), (0.5, &*labels[0]), (1.0, &*labels[1])];
    let (behind, ago) = span.behind(taken, shift);
    let ago = ago * every;
    let frame = frame.map(|p| card.at(p.x, p.y));
    let primary = card.pen.theme.primary;
    let mut s = Sheet::new(card.scene, card.pen, card.p0, k * SHIPPED, card.fade);
    let graph = Graph {
        frame,
        series: Series::Single(&shares),
        marks: &marks,
        under: Under::Times {
            span: n as f32 * every,
            ago,
        },
        colors: [primary; 2],
        shift: span.view.live.then_some(shift),
        wash: true,
        taken: end,
        view: Some(span.view),
    };
    let across = graph.across(&mut s);
    zoom.drawn(taken, across);
    let lit = graph.draw(&mut s, pointer);
    // The line under the graph tells what the lit column was, so that the
    // large figure above stays the one now.
    let (said, value) = match &lit {
        Some(lit) => {
            let ago = ((n + 1 - lit.end) as f32 + behind + shift) * every;
            (graph::ago(ago), highest(&values[lit.clone()]))
        }
        None => (graph::spanned(n as f32 * every, ago), highest(&values[1..])),
    };
    let value = format!("{} {}", plot.write(value), plot.unit);
    let face = Family::Sans.into();
    graph::readout(
        &mut s,
        frame,
        &said,
        &[],
        &[(value, primary)],
        face,
        lit.is_none(),
    );
}

// ── The memory ───────────────────────────────────────────────────────────────

fn memory(
    card: &mut Card,
    [a, b]: [Point; 2],
    k: f32,
    bold: &str,
    lit: Option<usize>,
    scrolled: [f32; 3],
) {
    let f = about::figures();
    let mem = &f.mem;
    let (t, fade) = (card.pen.theme.clone(), card.fade);
    card.write(
        "IN USE",
        card.at(a.x, a.y + 10.0 * k),
        Align::Start,
        8.5 * k,
        card.ink(0.45),
    );
    let big = 19.0 * k;
    let value = format!("{:.1}", mem.rss as f64 / 1024.0);
    card.write(
        &value,
        card.at(a.x, a.y + 31.0 * k),
        Align::Start,
        big,
        card.ink(0.95),
    );
    let w = card.pen.width(&value, big);
    let at = card.at(a.x + w + 5.0 * k, a.y + 33.0 * k);
    card.write("MiB", at, Align::Start, 10.0 * k, card.ink(0.5));
    let small = 9.5 * k;
    let peak = format!("most so far {}", crate::units::mib(mem.peak));
    card.write(
        &peak,
        card.at(b.x, a.y + 22.0 * k),
        Align::End,
        small,
        card.ink(0.55),
    );
    let more = format!(
        "virtual {} · swapped {}",
        crate::units::mib(mem.virt),
        crate::units::mib(mem.swap)
    );
    card.write(
        &more,
        card.at(b.x, a.y + 36.0 * k),
        Align::End,
        small,
        card.ink(0.4),
    );
    // The parts' bar spans the most so far rather than what is in use, so
    // that its empty end shows how far below its peak tonish is.
    let (y0, y1) = (a.y + 48.0 * k, a.y + 60.0 * k);
    let radius = (y1 - y0) / 2.0;
    card.fill(rect(a.x, y0, b.x, y1), radius, card.ink(0.06));
    let colors = [
        t.primary.alpha(fade),
        t.primary.mix(t.on_surface, 0.55).alpha(0.85 * fade),
        t.on_surface.alpha(0.32 * fade),
    ];
    let parts = [
        (
            "Heap and stacks",
            mem.anon,
            "Scenes, glyphs and the drivers' working memory.",
        ),
        (
            "Files and libraries",
            mem.file,
            "Fonts and libraries, shared with other programs.",
        ),
        (
            "Shared buffers",
            mem.shmem,
            "Frames and GPU buffers the compositor reads.",
        ),
    ];
    let whole = mem.peak.max(mem.rss).max(1) as f32;
    let span = b.x - a.x;
    let mut x = a.x;
    let drawn: Vec<usize> = (0..3).filter(|&i| parts[i].1 > 0).collect();
    for (n, &i) in drawn.iter().enumerate() {
        let w = span * parts[i].1 as f32 / whole;
        let left = if n == 0 { radius } else { 0.0 };
        let right = if n + 1 == drawn.len() {
            radius.min(w)
        } else {
            0.0
        };
        let gap = if n + 1 == drawn.len() { 0.0 } else { 1.5 * k };
        if w - gap > 0.5 {
            card.scene.push(RoundedRect {
                p0: card.at(x, y0),
                p1: card.at(x + w - gap, y1),
                radii: [left, right, right, left],
                color: colors[i],
            });
        }
        x += w;
    }
    let rss = mem.rss.max(1) as f32;
    let boxes = part_boxes(a.y, k);
    for (i, (name, kib, what)) in parts.iter().enumerate() {
        let (top, h) = boxes[i];
        let open = about::mem_open(i);
        let shade = if lit == Some(i) { 0.06 } else { 0.035 };
        card.fill(rect(a.x, top, b.x, top + h), 8.0 * k, card.ink(shade));
        let (x0, x1) = (a.x + 10.0 * k, b.x - 10.0 * k);
        let line1 = top + 12.0 * k;
        card.scene.push(Circle {
            center: card.at(x0 + 4.0 * k, line1),
            r: 4.0 * k,
            color: colors[i],
        });
        let at = card.at(x0 + 14.0 * k, line1);
        let ink = card.ink(0.9);
        card.pen.write_in(
            Face::Named(bold),
            card.scene,
            name,
            at,
            Align::Start,
            11.0 * k,
            ink,
        );
        let arrow = card.ink(0.55);
        let at = card.at(x1 - 4.0 * k, line1);
        card.icon(super::draw::chevron(open), at, super::draw::CHEVRON, arrow);
        let end = x1 - 16.0 * k;
        let share = format!("{:>3.0} %", 100.0 * *kib as f32 / rss);
        card.write(
            &share,
            card.at(end, line1),
            Align::End,
            9.5 * k,
            card.ink(0.45),
        );
        let sw = card.pen.width(&share, 9.5 * k);
        let size = crate::units::mib(*kib);
        let at = card.at(end - sw - 10.0 * k, line1);
        card.write(&size, at, Align::End, 10.5 * k, card.ink(0.9));
        let room = x1 - x0;
        let what = card.pen.fit_in(Family::Sans, what, room, 9.0 * k);
        card.write(
            &what,
            card.at(x0, top + 27.0 * k),
            Align::Start,
            9.0 * k,
            card.ink(0.45),
        );
        let pieces = &mem.tops[i];
        if !open {
            let largest = (pieces.iter().take(3))
                .map(|(n, kib)| format!("{n} {:.1}", *kib as f64 / 1024.0))
                .collect::<Vec<_>>()
                .join("  ·  ");
            let more = pieces.len().saturating_sub(3);
            let largest = match (largest.is_empty(), more) {
                (true, _) => "–".into(),
                (false, 0) => format!("MiB  {largest}"),
                (false, n) => format!("MiB  {largest}  ·  {n} more"),
            };
            let largest = card.pen.fit_in(Family::Sans, &largest, room, 9.0 * k);
            let at = card.at(x0, top + 41.0 * k);
            card.write(&largest, at, Align::Start, 9.0 * k, card.ink(0.62));
            continue;
        }
        // The bars are scaled to the largest piece, so that it fills the
        // line, while the shares written beside them are of the whole part.
        let most = pieces.first().map_or(1, |p| p.1).max(1) as f32;
        let whole = pieces.iter().map(|p| p.1).sum::<u64>().max(1) as f32;
        let (l0, l1) = (top + OPEN_HEAD * k, top + h - 6.0 * k);
        let most_down = (pieces.len().saturating_sub(SHOWN) as f32 * ITEM * k).max(0.0);
        let down = scrolled[i].clamp(0.0, most_down);
        let shown = card
            .scene
            .set_window(Some(Window::new([card.at(a.x, l0), card.at(b.x, l1)])));
        if most_down > 0.0 {
            let span = l1 - l0;
            let thumb = span * SHOWN as f32 / pieces.len() as f32;
            let y = l0 + (span - thumb) * down / most_down;
            let x = b.x - 4.0 * k;
            card.fill(rect(x - 1.5 * k, l0, x, l1), 1.0 * k, card.ink(0.06));
            card.fill(rect(x - 1.5 * k, y, x, y + thumb), 1.0 * k, card.ink(0.35));
        }
        for (n, (piece, kib)) in pieces.iter().enumerate() {
            let y = l0 + n as f32 * ITEM * k - down;
            if y + ITEM * k < l0 || y > l1 {
                continue;
            }
            let bar = rect(
                x0,
                y + 2.0 * k,
                x0 + room * *kib as f32 / most,
                y + ITEM * k - 2.0 * k,
            );
            card.fill(bar, 3.0 * k, colors[i].alpha(0.16 * fade));
            let mid = y + ITEM * k / 2.0;
            let size = if *kib < 1024 {
                format!("{kib} KiB")
            } else {
                format!("{:.1} MiB", *kib as f64 / 1024.0)
            };
            let share = format!("{:>3.0} %", 100.0 * *kib as f32 / whole);
            card.write(&share, card.at(x1, mid), Align::End, 9.0 * k, card.ink(0.4));
            let sw = card.pen.width(&share, 9.0 * k);
            card.write(
                &size,
                card.at(x1 - sw - 10.0 * k, mid),
                Align::End,
                9.5 * k,
                card.ink(0.85),
            );
            let zw = card.pen.width(&size, 9.5 * k);
            let room = room - sw - zw - 30.0 * k;
            let piece = card.pen.fit_in(Family::Sans, piece, room, 9.5 * k);
            card.write(
                &piece,
                card.at(x0 + 6.0 * k, mid),
                Align::Start,
                9.5 * k,
                card.ink(0.8),
            );
        }
        card.scene.set_window(shown);
    }
}

/// How many pieces an opened part shows at once.
pub(super) const SHOWN: usize = 5;

impl Settings {
    /// The opened part whose list, longer than it shows, is at `local` in a
    /// window `size` large, and how far down it scrolls at most.
    pub(super) fn memory_list_at(
        &self,
        local: (f32, f32),
        size: (f32, f32),
    ) -> Option<(usize, f32)> {
        let laid = self.lay(size);
        let p =
            (laid.rows.iter()).find(|p| matches!(p.row.control, Control::Board(Board::Memory)))?;
        let k = self.m.small() / 10.5;
        let (x0, x1) = (p.group[0].x + self.m.inset(), p.group[1].x - self.m.inset());
        let counts = about::piece_counts();
        let boxes = part_boxes(p.top() + 2.0, k);
        (0..3).find_map(|i| {
            let (top, h) = boxes[i];
            let (l0, l1) = (top + OPEN_HEAD * k, top + h - 6.0 * k);
            let inside = (x0..x1).contains(&local.0) && (l0..l1).contains(&local.1);
            let most = counts[i].saturating_sub(SHOWN) as f32 * ITEM * k;
            (about::mem_open(i) && inside && most > 0.0).then_some((i, most))
        })
    }
}

/// The height of an opened part's name and description above its pieces,
/// before scaling by `k`.
pub(super) const OPEN_HEAD: f32 = 36.0;
/// The height of each piece's line, before scaling by `k`.
pub(super) const ITEM: f32 = 17.0;
/// The height at the top of an opened part where a press closes it, its
/// name and description, before scaling by `k`. A closed part opens on a
/// press anywhere in it.
pub(super) const HEAD: f32 = 34.0;

/// Each part's box, its top and its height, on a memory block whose top is
/// `y`, as the parts are open now.
pub(super) fn part_boxes(y: f32, k: f32) -> [(f32, f32); 3] {
    let counts = about::piece_counts();
    let mut top = y + 72.0 * k;
    [0, 1, 2].map(|i| {
        let h = if about::mem_open(i) {
            (OPEN_HEAD + counts[i].min(SHOWN) as f32 * ITEM + 6.0) * k
        } else {
            (PART - 6.0) * k
        };
        let b = (top, h);
        top += h + 6.0 * k;
        b
    })
}

/// The memory block's height, at `k`, as its parts are open now.
pub(super) fn memory_height(k: f32) -> f32 {
    let boxes = part_boxes(0.0, k);
    let (top, h) = boxes[2];
    top + h
}

/// A closed part's box with the gap after it, before scaling by `k`.
pub(super) const PART: f32 = 56.0;
