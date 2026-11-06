//! The About page's blocks, each drawn whole across its group rather than
//! as a row of a label and a control: the build, the figures as tiles with
//! their last seconds as bars, and the memory in its parts.

use renderer::{Circle, Point, Rgba, RoundedRect, Window};

use super::draw::Card;
use super::layout::{Placed, rect};
use super::pages::{Board, Control};
use super::*;
use crate::about::{self, Sample};
use crate::fonts::{Face, Family};
use crate::widgets::Align;

impl Settings {
    pub(super) fn draw_board(&self, card: &mut Card, p: &Placed, b: Board) {
        let k = self.m.small() / 10.5;
        let (x0, x1) = (p.group[0].x + self.m.inset(), p.group[1].x - self.m.inset());
        let y0 = p.top() + 2.0;
        let r = rect(x0, y0, x1, y0 + b.height(self.m));
        let m = self.m;
        let family = self
            .measured
            .as_ref()
            .map_or("sans-serif", |(f, ..)| f.as_str());
        let bold = crate::fonts::pattern(family, 800);
        match b {
            Board::Build => build(card, r, k, m, &bold),
            Board::Now => now(card, r, k, m),
            Board::Memory => {
                let lit = match self.hovered {
                    Some(super::layout::Hit::MemPart(i)) => Some(i),
                    _ => None,
                };
                memory(card, r, k, &bold, lit, self.mem_scroll)
            }
        }
    }
}

fn mono(card: &mut Card, text: &str, at: Point, align: Align, size: f32, color: Rgba) {
    card.pen
        .write_in(Family::Mono, card.scene, text, at, align, size, color);
}

/// A pill with `text` in it, whose left end is at `x` and middle at `y`.
/// Returns its right end.
fn chip(card: &mut Card, text: &str, (x, y): (f32, f32), k: f32, fill: Rgba, ink: Rgba) -> f32 {
    let size = 10.0 * k;
    let w = card.pen.width_in(Family::Mono, text, size) + 14.0 * k;
    let h = 18.0 * k;
    card.fill(rect(x, y - h / 2.0, x + w, y + h / 2.0), h / 2.0, fill);
    mono(
        card,
        text,
        card.at(x + w / 2.0, y),
        Align::Middle,
        size,
        ink,
    );
    x + w
}

fn build(card: &mut Card, [a, _]: [Point; 2], k: f32, m: Metrics, bold: &str) {
    let (t, fade) = (card.pen.theme.clone(), card.fade);
    let accent = t.primary.alpha(fade);
    let name_size = m.label() * 2.3;
    let name_y = a.y + 24.0 * k;
    let at = card.at(a.x, name_y);
    let ink = card.ink(0.96);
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
    let vsize = m.label() * 1.15;
    let at = card.at(a.x + w + 10.0 * k, name_y + 3.0 * k);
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
    chip(
        card,
        profile,
        (a.x + w + vw + 20.0 * k, name_y + 3.0 * k),
        k,
        card.ink(0.07),
        card.ink(0.7),
    );
    let small = 10.5 * k;
    let (hash, dirty) = about::commit_hash();
    let mut x = a.x;
    let y = a.y + 52.0 * k;
    let mut part = |card: &mut Card, text: &str, color: Rgba| {
        mono(card, text, card.at(x, y), Align::Start, small, color);
        x += card.pen.width_in(Family::Mono, text, small) + 10.0 * k;
    };
    part(
        card,
        if hash.is_empty() { "no commit" } else { hash },
        card.ink(0.75),
    );
    if dirty {
        part(card, "+ changes", t.primary.alpha(0.85 * fade));
    }
    part(card, "·", card.ink(0.3));
    part(card, &format!("built {}", about::built()), card.ink(0.5));
}

struct Tile<'a> {
    label: &'a str,
    value: String,
    unit: &'a str,
    under: String,
    bars: Option<Vec<f32>>,
}

fn now(card: &mut Card, [a, b]: [Point; 2], k: f32, _m: Metrics) {
    let f = about::figures();
    let history = about::history();
    let series = |pick: fn(&Sample) -> f32| Some(history.iter().map(pick).collect::<Vec<_>>());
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
    let monitors = match f.monitors.as_slice() {
        [] => "no monitor".into(),
        [one] => one.clone(),
        many => format!("{} monitors", many.len()),
    };
    let tiles = [
        Tile {
            label: "FRAMES A SECOND",
            value: f.fps.to_string(),
            unit: "fps",
            under: on,
            bars: series(|s| s.fps),
        },
        Tile {
            label: "FRAME TIME",
            value: if f.fps == 0 {
                "–".into()
            } else {
                format!("{:.2}", f.frame_ms)
            },
            unit: if f.fps == 0 { "" } else { "ms" },
            under: if f.fps == 0 {
                "nothing drawn".into()
            } else {
                format!("at most {:.2} ms", f.max_ms)
            },
            bars: series(|s| s.frame_ms),
        },
        Tile {
            label: "CPU",
            value: format!("{:.1}", f.cpu),
            unit: "%",
            under: "of one core, every thread".into(),
            bars: series(|s| s.cpu),
        },
        Tile {
            label: "RUNNING FOR",
            value: about::running_for(),
            unit: "",
            under: monitors,
            bars: None,
        },
    ];
    let gap = 8.0 * k;
    let w = (b.x - a.x - gap) / 2.0;
    let h = 84.0 * k;
    for (i, tile) in tiles.iter().enumerate() {
        let x = a.x + (i % 2) as f32 * (w + gap);
        let y = a.y + (i / 2) as f32 * (h + gap);
        draw_tile(card, rect(x, y, x + w, y + h), tile, k);
    }
}

fn draw_tile(card: &mut Card, r: [Point; 2], tile: &Tile, k: f32) {
    let [a, b] = r;
    let (t, fade) = (card.pen.theme.clone(), card.fade);
    card.fill(r, 10.0 * k, card.ink(0.045));
    let pad = 11.0 * k;
    let x = a.x + pad;
    let label = card.at(x, a.y + 14.0 * k);
    card.write(tile.label, label, Align::Start, 8.5 * k, card.ink(0.45));
    let big = 19.0 * k;
    let at = card.at(x, a.y + 35.0 * k);
    mono(card, &tile.value, at, Align::Start, big, card.ink(0.95));
    if !tile.unit.is_empty() {
        let w = card.pen.width_in(Family::Mono, &tile.value, big);
        let at = card.at(x + w + 5.0 * k, a.y + 37.0 * k);
        card.write(tile.unit, at, Align::Start, 10.0 * k, card.ink(0.5));
    }
    let size = 9.5 * k;
    let room = b.x - a.x - 2.0 * pad;
    let under = card.pen.fit_in(Family::Sans, &tile.under, room, size);
    let at = card.at(x, a.y + 54.0 * k);
    card.write(&under, at, Align::Start, size, card.ink(0.5));
    let Some(bars) = &tile.bars else {
        return;
    };
    let (y0, y1) = (a.y + 63.0 * k, b.y - 9.0 * k);
    let n = about::KEPT;
    let step = room / n as f32;
    let most = bars.iter().copied().fold(0.0f32, f32::max);
    let first = n - bars.len().min(n);
    for slot in 0..n {
        let bx = x + slot as f32 * step;
        let v = slot.checked_sub(first).and_then(|i| bars.get(i)).copied();
        let share = match v {
            Some(v) if most > 0.0 => (v / most).clamp(0.0, 1.0),
            _ => 0.0,
        };
        let top = y1 - (y1 - y0) * share;
        let latest = slot == n - 1 && v.is_some();
        let color = match (v, latest) {
            (None, _) => t.on_surface.alpha(0.05 * fade),
            (Some(_), true) => t.primary.alpha(fade),
            (Some(_), false) => t.primary.alpha(0.45 * fade),
        };
        let w = (step - 1.6 * k).max(1.0);
        card.scene.push(RoundedRect {
            p0: card.at(bx, top.min(y1 - 1.5 * k)),
            p1: card.at(bx + w, y1),
            radii: [w.min(2.0 * k) / 2.0; 4],
            color,
        });
    }
}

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
    mono(
        card,
        &value,
        card.at(a.x, a.y + 31.0 * k),
        Align::Start,
        big,
        card.ink(0.95),
    );
    let w = card.pen.width_in(Family::Mono, &value, big);
    let at = card.at(a.x + w + 5.0 * k, a.y + 33.0 * k);
    card.write("MiB", at, Align::Start, 10.0 * k, card.ink(0.5));
    let small = 9.5 * k;
    let peak = format!("most so far {}", crate::units::mib(mem.peak));
    mono(
        card,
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
    mono(
        card,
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
        super::draw::chevron(card.scene, card.at(x1 - 4.0 * k, line1), open, arrow);
        let end = x1 - 16.0 * k;
        let share = format!("{:>3.0} %", 100.0 * *kib as f32 / rss);
        mono(
            card,
            &share,
            card.at(end, line1),
            Align::End,
            9.5 * k,
            card.ink(0.45),
        );
        let sw = card.pen.width_in(Family::Mono, &share, 9.5 * k);
        let size = crate::units::mib(*kib);
        let at = card.at(end - sw - 10.0 * k, line1);
        mono(card, &size, at, Align::End, 10.5 * k, card.ink(0.9));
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
            let largest = card.pen.fit_in(Family::Mono, &largest, room, 9.0 * k);
            let at = card.at(x0, top + 41.0 * k);
            mono(card, &largest, at, Align::Start, 9.0 * k, card.ink(0.62));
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
            mono(
                card,
                &share,
                card.at(x1, mid),
                Align::End,
                9.0 * k,
                card.ink(0.4),
            );
            let sw = card.pen.width_in(Family::Mono, &share, 9.0 * k);
            mono(
                card,
                &size,
                card.at(x1 - sw - 10.0 * k, mid),
                Align::End,
                9.5 * k,
                card.ink(0.85),
            );
            let zw = card.pen.width_in(Family::Mono, &size, 9.5 * k);
            let room = room - sw - zw - 30.0 * k;
            let piece = card.pen.fit_in(Family::Mono, piece, room, 9.5 * k);
            mono(
                card,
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
    /// The opened part whose list, longer than it shows, is at `local` on a
    /// card `size` large, and how far down it scrolls at most.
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
