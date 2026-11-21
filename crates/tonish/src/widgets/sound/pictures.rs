//! Pictures of what plays and hears sound, drawn once for each size and
//! colour as pixmaps: their cones, arcs and slants are no shape the glyphs
//! are built of, which are upright boxes, rings and dots.
//!
//! Each is a signed distance from its outline, in shares of its square,
//! which gives every corner its rounding and every stroke its round ends,
//! and the edge its coverage of each pixel exactly, at any size.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use renderer::{Pixmap, Rgba};

use crate::sync::lock;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Picture {
    /// A speaker with this many waves, 0 to 2.
    Speaker(u8),
    /// A speaker with a cross.
    Muted,
    Mic,
    /// A microphone struck through.
    MicMuted,
    Headphones,
    Display,
    /// A chevron up over one down, as a button that opens a menu has.
    Updown,
    Check,
    /// A chevron pointing right, or left.
    Right,
    Left,
    /// A speech bubble, a terminal, a note, and two layers, for the special
    /// workspaces by what their names say they hold.
    Chat,
    Terminal,
    Music,
    Layers,
    /// A network of three boxes, as a wired connection is marked; Wi-Fi's
    /// fan with this many arcs, 0 to 3; and struck through, for none.
    Wired,
    Wifi(u8),
    Offline,
    /// A shield, for a VPN; with a check in it, for one that carries the
    /// traffic; and struck through, for none.
    Shield,
    Guarded,
    Unguarded,
    /// A bolt, for the fastest server, and a lens, for a search.
    Bolt,
    Lens,
    /// Bluetooth's rune, and struck through, for an adapter that is off.
    Bluetooth,
    BluetoothOff,
    /// What a Bluetooth device is, by the icon it names.
    Gamepad,
    Keyboard,
    Mouse,
    Phone,
    /// A box, for packages to update.
    Package,
    /// The updater's buttons: an arrow round, to look again; one down
    /// into a tray, to update; a page of news; a square, to stop; a circle
    /// struck through, to leave a package out, and one with a plus, to
    /// take it in again.
    Refresh,
    Download,
    News,
    Stop,
    Exclude,
    Include,
    /// An arrow out of a box, to open something elsewhere, as in the
    /// browser.
    External,
}

/// How much of its square `p`'s outline spans down, from its top to its
/// bottom, which differs as their shapes do: a speaker is a low wedge, the
/// rune a tall stroke.
fn ink(p: Picture) -> f32 {
    match p {
        Picture::Speaker(_) | Picture::Muted => 0.62,
        Picture::Mic | Picture::MicMuted => 0.82,
        Picture::Wired => 0.8,
        Picture::Wifi(_) | Picture::Offline => 0.78,
        Picture::Shield | Picture::Guarded | Picture::Unguarded => 0.84,
        Picture::Bluetooth | Picture::BluetoothOff => 0.86,
        Picture::Package => 0.84,
        Picture::Gamepad => 0.72,
        _ => 0.85,
    }
}

/// The square to draw `p` in for its outline to stand `high`, as every
/// widget's picture on the bar does, whatever its shape.
pub(crate) fn square(p: Picture, high: f32) -> f32 {
    high / ink(p)
}

/// How thick the strokes are, as a share of the square.
const STROKE: f32 = 0.085;

/// `p` in `color`, `px` physical pixels square.
pub(crate) fn pixmap(p: Picture, px: usize, color: Rgba) -> Arc<Pixmap> {
    type Kept = HashMap<(Picture, usize, [u8; 4]), Arc<Pixmap>>;
    static KEPT: Mutex<Option<Kept>> = Mutex::new(None);
    let key = (p, px.max(4), [color.r, color.g, color.b, color.a]);
    let mut kept = lock(&KEPT);
    let kept = kept.get_or_insert_with(HashMap::new);
    if let Some(found) = kept.get(&key) {
        return found.clone();
    }
    // A theme fading in asks for many colours, each once.
    if kept.len() > 96 {
        kept.clear();
    }
    let n = key.1;
    let mut rgba = Vec::with_capacity(n * n * 4);
    for py in 0..n {
        for px in 0..n {
            let x = (px as f32 + 0.5) / n as f32;
            let y = (py as f32 + 0.5) / n as f32;
            // A pixel's share inside the outline, from the distance to it
            // in pixels.
            let cover = (0.5 - distance(p, x, y) * n as f32).clamp(0.0, 1.0);
            let a = (f32::from(color.a) * cover).round() as u8;
            rgba.extend_from_slice(&[color.r, color.g, color.b, a]);
        }
    }
    let pixmap = Pixmap::new((n, n), rgba);
    kept.insert(key, pixmap.clone());
    pixmap
}

/// How far the point `x`, `y` of the square, from 0 to 1, is outside `p`:
/// below 0 inside.
fn distance(p: Picture, x: f32, y: f32) -> f32 {
    let at = (x, y);
    let w = STROKE / 2.0;
    match p {
        Picture::Speaker(waves) => {
            let mut d = speaker(at);
            if waves >= 1 {
                d = d.min(arc(at, (0.53, 0.5), 0.15, 0.0, 48.0) - w);
            }
            if waves >= 2 {
                d = d.min(arc(at, (0.53, 0.5), 0.3, 0.0, 52.0) - w);
            }
            d
        }
        Picture::Muted => {
            let cross = segment(at, (0.66, 0.39), (0.88, 0.61)).min(segment(
                at,
                (0.66, 0.61),
                (0.88, 0.39),
            ));
            speaker(at).min(cross - w)
        }
        Picture::Mic => mic(at),
        Picture::MicMuted => {
            let slash = segment(at, (0.16, 0.12), (0.84, 0.88));
            // The slash cuts a gap of its own through the microphone.
            let cut = mic(at).max(-(slash - w - 0.07));
            cut.min(slash - w)
        }
        Picture::Headphones => {
            let band = arc(at, (0.5, 0.56), 0.33, -90.0, 84.0) - w;
            let cups = rounded(at, (0.12, 0.52), (0.31, 0.86), 0.07).min(rounded(
                at,
                (0.69, 0.52),
                (0.88, 0.86),
                0.07,
            ));
            band.min(cups)
        }
        Picture::Display => {
            let screen = rounded(at, (0.1, 0.17), (0.9, 0.7), 0.08).abs() - w;
            let stand = segment(at, (0.5, 0.71), (0.5, 0.82)) - w;
            let foot = segment(at, (0.33, 0.85), (0.67, 0.85)) - w;
            screen.min(stand).min(foot)
        }
        Picture::Updown => {
            let w = 0.055;
            let up = segment(at, (0.3, 0.38), (0.5, 0.2)).min(segment(at, (0.5, 0.2), (0.7, 0.38)));
            let down =
                segment(at, (0.3, 0.62), (0.5, 0.8)).min(segment(at, (0.5, 0.8), (0.7, 0.62)));
            up.min(down) - w
        }
        Picture::Right => {
            let w = 0.055;
            segment(at, (0.4, 0.26), (0.62, 0.5)).min(segment(at, (0.62, 0.5), (0.4, 0.74))) - w
        }
        Picture::Left => {
            let w = 0.055;
            segment(at, (0.6, 0.26), (0.38, 0.5)).min(segment(at, (0.38, 0.5), (0.6, 0.74))) - w
        }
        Picture::Check => {
            let w = 0.055;
            segment(at, (0.2, 0.52), (0.41, 0.72)).min(segment(at, (0.41, 0.72), (0.8, 0.3))) - w
        }
        Picture::Chat => {
            let bubble = rounded(at, (0.12, 0.17), (0.88, 0.7), 0.14).abs() - w;
            let tail =
                segment(at, (0.3, 0.7), (0.26, 0.87)).min(segment(at, (0.26, 0.87), (0.47, 0.7)));
            bubble.min(tail - w)
        }
        Picture::Terminal => {
            let frame = rounded(at, (0.1, 0.16), (0.9, 0.84), 0.13).abs() - w;
            let prompt =
                segment(at, (0.29, 0.38), (0.43, 0.5)).min(segment(at, (0.43, 0.5), (0.29, 0.62)));
            let line = segment(at, (0.51, 0.63), (0.71, 0.63));
            frame.min(prompt.min(line) - w)
        }
        Picture::Music => {
            let stems = segment(at, (0.39, 0.72), (0.39, 0.22))
                .min(segment(at, (0.39, 0.22), (0.81, 0.14)))
                .min(segment(at, (0.81, 0.14), (0.81, 0.64)));
            let head = |c: (f32, f32)| (at.0 - c.0).hypot(at.1 - c.1) - 0.11;
            (stems - w).min(head((0.28, 0.73))).min(head((0.7, 0.65)))
        }
        Picture::Wired => {
            let boxes = [
                ((0.38, 0.12), (0.62, 0.34)),
                ((0.1, 0.66), (0.34, 0.88)),
                ((0.66, 0.66), (0.9, 0.88)),
            ];
            let boxes = (boxes.iter())
                .map(|&(p0, p1)| rounded(at, p0, p1, 0.05).abs())
                .fold(f32::MAX, f32::min);
            let lines = segment(at, (0.5, 0.34), (0.5, 0.5))
                .min(segment(at, (0.22, 0.5), (0.78, 0.5)))
                .min(segment(at, (0.22, 0.5), (0.22, 0.66)))
                .min(segment(at, (0.78, 0.5), (0.78, 0.66)));
            boxes.min(lines) - w
        }
        Picture::Wifi(arcs) => wifi(at, arcs),
        Picture::Offline => {
            let slash = segment(at, (0.14, 0.12), (0.86, 0.88));
            let cut = wifi(at, 3).max(-(slash - w - 0.07));
            cut.min(slash - w)
        }
        Picture::Shield => shield(at).abs() - w,
        Picture::Guarded => {
            let check =
                segment(at, (0.35, 0.5), (0.46, 0.61)).min(segment(at, (0.46, 0.61), (0.66, 0.39)));
            shield(at).abs().min(check) - w
        }
        Picture::Unguarded => {
            let slash = segment(at, (0.14, 0.12), (0.86, 0.88));
            let cut = (shield(at).abs() - w).max(-(slash - w - 0.07));
            cut.min(slash - w)
        }
        Picture::Bolt => {
            polygon(
                at,
                &[
                    (0.58, 0.08),
                    (0.22, 0.56),
                    (0.48, 0.56),
                    (0.42, 0.92),
                    (0.78, 0.44),
                    (0.52, 0.44),
                ],
            ) - 0.01
        }
        Picture::Lens => {
            let ring = ((at.0 - 0.43).hypot(at.1 - 0.43) - 0.24).abs();
            ring.min(segment(at, (0.61, 0.61), (0.82, 0.82))) - w
        }
        Picture::Bluetooth => rune(at),
        Picture::BluetoothOff => {
            let slash = segment(at, (0.16, 0.14), (0.84, 0.86));
            let cut = rune(at).max(-(slash - w - 0.07));
            cut.min(slash - w)
        }
        Picture::Gamepad => xbox(at, w),
        Picture::Keyboard => {
            let body = rounded(at, (0.06, 0.26), (0.94, 0.74), 0.09).abs() - w;
            let key = |x: f32| (at.0 - x).hypot(at.1 - 0.42) - 0.04;
            let keys = [0.24, 0.41, 0.59, 0.76]
                .into_iter()
                .map(key)
                .fold(f32::MAX, f32::min);
            body.min(keys)
                .min(segment(at, (0.32, 0.6), (0.68, 0.6)) - w)
        }
        Picture::Mouse => {
            let body = rounded(at, (0.27, 0.1), (0.73, 0.9), 0.23).abs() - w;
            body.min(segment(at, (0.5, 0.23), (0.5, 0.37)) - w)
        }
        Picture::Phone => {
            let body = rounded(at, (0.28, 0.08), (0.72, 0.92), 0.09).abs() - w;
            body.min(segment(at, (0.44, 0.79), (0.56, 0.79)) - w)
        }
        Picture::Package => {
            let outline = polygon(
                at,
                &[
                    (0.5, 0.1),
                    (0.87, 0.29),
                    (0.87, 0.71),
                    (0.5, 0.9),
                    (0.13, 0.71),
                    (0.13, 0.29),
                ],
            );
            let edges = segment(at, (0.13, 0.29), (0.5, 0.48))
                .min(segment(at, (0.87, 0.29), (0.5, 0.48)))
                .min(segment(at, (0.5, 0.48), (0.5, 0.9)));
            (outline.abs() - w).min(edges - w)
        }
        Picture::Refresh => {
            let ring = arc(at, (0.5, 0.52), 0.3, 150.0, 145.0);
            let head = segment(at, (0.74, 0.18), (0.76, 0.37)).min(segment(
                at,
                (0.76, 0.37),
                (0.57, 0.36),
            ));
            ring.min(head) - w
        }
        Picture::Download => {
            let shaft = segment(at, (0.5, 0.12), (0.5, 0.62));
            let head =
                segment(at, (0.31, 0.44), (0.5, 0.63)).min(segment(at, (0.5, 0.63), (0.69, 0.44)));
            let tray = segment(at, (0.15, 0.64), (0.15, 0.85))
                .min(segment(at, (0.15, 0.85), (0.85, 0.85)))
                .min(segment(at, (0.85, 0.85), (0.85, 0.64)));
            shaft.min(head).min(tray) - w
        }
        Picture::News => {
            let page = rounded(at, (0.13, 0.17), (0.87, 0.83), 0.09).abs() - w;
            let lines = segment(at, (0.29, 0.36), (0.71, 0.36))
                .min(segment(at, (0.29, 0.5), (0.71, 0.5)))
                .min(segment(at, (0.29, 0.64), (0.55, 0.64)));
            page.min(lines - w)
        }
        Picture::Stop => rounded(at, (0.27, 0.27), (0.73, 0.73), 0.07),
        Picture::Exclude => {
            let ring = ((at.0 - 0.5).hypot(at.1 - 0.5) - 0.34).abs();
            ring.min(segment(at, (0.26, 0.26), (0.74, 0.74))) - w
        }
        Picture::Include => {
            let ring = ((at.0 - 0.5).hypot(at.1 - 0.5) - 0.34).abs();
            let plus =
                segment(at, (0.5, 0.33), (0.5, 0.67)).min(segment(at, (0.33, 0.5), (0.67, 0.5)));
            ring.min(plus) - w
        }
        Picture::External => {
            let frame = segment(at, (0.46, 0.2), (0.2, 0.2))
                .min(segment(at, (0.2, 0.2), (0.2, 0.8)))
                .min(segment(at, (0.2, 0.8), (0.8, 0.8)))
                .min(segment(at, (0.8, 0.8), (0.8, 0.54)));
            let arrow = segment(at, (0.46, 0.54), (0.82, 0.18))
                .min(segment(at, (0.58, 0.18), (0.82, 0.18)))
                .min(segment(at, (0.82, 0.18), (0.82, 0.42)));
            frame.min(arrow) - w
        }
        Picture::Layers => {
            let top = polygon(at, &[(0.5, 0.15), (0.87, 0.36), (0.5, 0.57), (0.13, 0.36)]);
            let under =
                segment(at, (0.13, 0.6), (0.5, 0.81)).min(segment(at, (0.5, 0.81), (0.87, 0.6)));
            (top.abs() - w).min(under - w)
        }
    }
}

/// A solid speaker, its box and its cone rounded at every corner: the
/// outline drawn in by the rounding, then grown out by it again.
fn speaker(at: (f32, f32)) -> f32 {
    const R: f32 = 0.045;
    const BODY: [(f32, f32); 6] = [
        (0.12 + R, 0.38 + R),
        (0.27, 0.38 + R),
        (0.47 - R, 0.2 + R * 1.6),
        (0.47 - R, 0.8 - R * 1.6),
        (0.27, 0.62 - R),
        (0.12 + R, 0.62 - R),
    ];
    polygon(at, &BODY) - R
}

/// Wi-Fi's fan from its dot up: the dot, and `arcs` of its three arcs.
fn wifi(at: (f32, f32), arcs: u8) -> f32 {
    let w = STROKE / 2.0;
    let c = (0.5, 0.8);
    let mut d = (at.0 - c.0).hypot(at.1 - c.1) - 0.075;
    for (i, r) in [0.22, 0.42, 0.62].into_iter().enumerate() {
        if usize::from(arcs) > i {
            d = d.min(arc(at, c, r, -90.0, 44.0) - w);
        }
    }
    d
}

/// Bluetooth's rune: a stem, and the two arrowheads that cross it.
/// An Xbox controller in outline: its body flowing into the two grips,
/// the left stick high and the right one low, as Xbox has them, and the
/// four face buttons as dots.
fn xbox(at: (f32, f32), w: f32) -> f32 {
    let body = rounded(at, (0.08, 0.25), (0.92, 0.53), 0.15);
    let grip = |a: (f32, f32), b: (f32, f32)| segment(at, a, b) - 0.115;
    let left = grip((0.27, 0.45), (0.17, 0.72));
    let right = grip((0.73, 0.45), (0.83, 0.72));
    let shape = smooth_min(smooth_min(body, left, 0.1), right, 0.1);
    // The arch between the grips, cut out of the body.
    let arch = (at.0 - 0.5).hypot(at.1 - 0.86) - 0.25;
    let shape = shape.max(-arch);
    let ring = |c: (f32, f32), r: f32| ((at.0 - c.0).hypot(at.1 - c.1) - r).abs() - w * 0.85;
    let dot = |c: (f32, f32), r: f32| (at.0 - c.0).hypot(at.1 - c.1) - r;
    let sticks = ring((0.29, 0.38), 0.065).min(ring((0.6, 0.47), 0.055));
    let buttons = [(0.72, 0.31), (0.66, 0.37), (0.78, 0.37), (0.72, 0.43)]
        .into_iter()
        .map(|c| dot(c, 0.028))
        .fold(f32::MAX, f32::min);
    (shape.abs() - w).min(sticks).min(buttons)
}

/// The union of two distances, rounded where they meet over `k`.
fn smooth_min(a: f32, b: f32, k: f32) -> f32 {
    let h = (0.5 + 0.5 * (b - a) / k).clamp(0.0, 1.0);
    b + (a - b) * h - k * h * (1.0 - h)
}

fn shield(at: (f32, f32)) -> f32 {
    polygon(
        at,
        &[
            (0.5, 0.1),
            (0.84, 0.23),
            (0.8, 0.58),
            (0.5, 0.9),
            (0.2, 0.58),
            (0.16, 0.23),
        ],
    )
}

fn rune(at: (f32, f32)) -> f32 {
    let w = STROKE / 2.0;
    let stem = segment(at, (0.5, 0.1), (0.5, 0.9));
    let upper = segment(at, (0.5, 0.1), (0.74, 0.31)).min(segment(at, (0.74, 0.31), (0.26, 0.69)));
    let lower = segment(at, (0.26, 0.31), (0.74, 0.69)).min(segment(at, (0.74, 0.69), (0.5, 0.9)));
    stem.min(upper).min(lower) - w
}

/// A solid capsule on a holder, a stem and a foot.
fn mic(at: (f32, f32)) -> f32 {
    let w = STROKE / 2.0;
    let capsule = rounded(at, (0.37, 0.08), (0.63, 0.56), 0.13);
    let holder = arc(at, (0.5, 0.4), 0.25, 90.0, 80.0) - w;
    let stem = segment(at, (0.5, 0.66), (0.5, 0.85)) - w;
    let foot = segment(at, (0.36, 0.87), (0.64, 0.87)) - w;
    capsule.min(holder).min(stem).min(foot)
}

/// From `at` to the polygon's outline, below 0 inside it.
fn polygon(at: (f32, f32), points: &[(f32, f32)]) -> f32 {
    let (x, y) = at;
    let mut d = f32::MAX;
    let mut odd = false;
    for (i, &a) in points.iter().enumerate() {
        let b = points[(i + 1) % points.len()];
        d = d.min(segment(at, a, b));
        if (a.1 > y) != (b.1 > y) && x < a.0 + (y - a.1) / (b.1 - a.1) * (b.0 - a.0) {
            odd = !odd;
        }
    }
    if odd { -d } else { d }
}

/// From `at` to the line from `a` to `b`.
fn segment(at: (f32, f32), a: (f32, f32), b: (f32, f32)) -> f32 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let t = (((at.0 - a.0) * dx + (at.1 - a.1) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
    (at.0 - a.0 - t * dx).hypot(at.1 - a.1 - t * dy)
}

/// From `at` to the arc of the circle round `c` of radius `r` that faces
/// `facing` degrees, 0 to the right and 90 down, `spread` degrees either
/// side of it.
fn arc(at: (f32, f32), c: (f32, f32), r: f32, facing: f32, spread: f32) -> f32 {
    let (dx, dy) = (at.0 - c.0, at.1 - c.1);
    let angle = dy.atan2(dx).to_degrees();
    let off = ((angle - facing + 540.0) % 360.0 - 180.0).abs();
    if off <= spread {
        return (dx.hypot(dy) - r).abs();
    }
    let end = |side: f32| {
        let a = (facing + side * spread).to_radians();
        (c.0 + r * a.cos(), c.1 + r * a.sin())
    };
    let (e0, e1) = (end(-1.0), end(1.0));
    (at.0 - e0.0)
        .hypot(at.1 - e0.1)
        .min((at.0 - e1.0).hypot(at.1 - e1.1))
}

/// From `at` to the box from `p0` to `p1` with corners of radius `r`,
/// below 0 inside it.
fn rounded(at: (f32, f32), p0: (f32, f32), p1: (f32, f32), r: f32) -> f32 {
    let (cx, cy) = ((p0.0 + p1.0) / 2.0, (p0.1 + p1.1) / 2.0);
    let (hx, hy) = ((p1.0 - p0.0) / 2.0 - r, (p1.1 - p0.1) / 2.0 - r);
    let (qx, qy) = ((at.0 - cx).abs() - hx, (at.1 - cy).abs() - hy);
    qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r
}
