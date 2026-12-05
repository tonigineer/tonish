//! The page under the disks' rule that a press on the Activity figure turns
//! to: a row with the button back, its title, and what the colours stand
//! for; and a line for each program that read and wrote the most over the
//! last reading, with its name, a bar of how much beside the busiest, and
//! its rates.

use std::sync::atomic::{AtomicBool, Ordering};

use renderer::{Point, Rgba, RoundedRect};

use super::pages;
use super::sample::{PROGRAMS, Program};
use crate::fonts::Family;
use crate::units::short;
use crate::widgets::Align;
use crate::widgets::sheet::{PAIR_FOOT, PAIR_ROWS, ROW, Sheet};

/// At the shipped size: how far down from the middle of the top row the
/// first program's line is, and how far apart their lines are.
const FIRST: f32 = 32.0;
const APART: f32 = 22.0;
/// At the shipped size, a program's bar: where it starts from the left,
/// how far short of the right it ends, which leaves the room for the rates,
/// and how thick it is.
const BAR_FROM: f32 = 130.0;
const BAR_SHORT: f32 = 90.0;
const BAR_THICK: f32 = 4.0;

/// Whether the page shows. Kept apart from the widget, which is made again
/// for new settings, as what a drive holds is.
static SHOWN: AtomicBool = AtomicBool::new(false);

pub(super) fn shown() -> bool {
    SHOWN.load(Ordering::Relaxed)
}

pub(super) fn show(shown: bool) {
    SHOWN.store(shown, Ordering::Relaxed);
}

/// Where the page ends, down the panel at the shipped size: under the room
/// of every program it may list, however many there are, so that the panel
/// doesn't grow and shrink as programs start and stop.
pub(super) fn height() -> f32 {
    PAIR_ROWS + FIRST + APART * (PROGRAMS - 1) as f32 + PAIR_FOOT
}

/// The page, of `programs` as the last reading has them, their reads in
/// `read`'s colour and their writes in `write`'s, the button back `lit`
/// under the pointer.
pub(super) fn draw(
    s: &mut Sheet,
    programs: Option<&[Program]>,
    [read, write]: [Rgba; 2],
    lit: bool,
) {
    let (left, right) = (s.left(), s.right());
    let x = pages::back(s, lit);
    let (at, ink) = (s.at(x, PAIR_ROWS), s.ink(0.92));
    s.pen
        .write(s.scene, "Programs", at, Align::Start, s.g(ROW), ink);
    let small = s.g(9.5);
    let mut x = right;
    let key = [
        ("write", s.faded(write)),
        ("·", s.ink(0.35)),
        ("read", s.faded(read)),
    ];
    for (word, ink) in key {
        let at = s.at(x, PAIR_ROWS);
        s.pen.write(s.scene, word, at, Align::End, small, ink);
        x -= s.pen.width(word, small) + s.g(4.0);
    }

    let first = PAIR_ROWS + FIRST;
    let programs = match programs {
        None => return note(s, first, "reading…"),
        Some([]) => return note(s, first, "None reading or writing"),
        Some(programs) => programs,
    };
    let most = (programs.iter())
        .map(|p| p.read + p.written)
        .fold(0.0, f32::max);
    let size = s.g(ROW);
    let bar = [left + s.g(BAR_FROM), right - s.g(BAR_SHORT)];
    for (k, p) in programs.iter().take(PROGRAMS).enumerate() {
        let y = first + APART * k as f32;
        let mut x = right;
        for (rate, color) in [(p.written, write), (p.read, read)] {
            let (text, at, ink) = (short(rate), s.at(x, y), s.faded(color));
            s.pen.write(s.scene, &text, at, Align::End, small, ink);
            x -= s.pen.width(&text, small) + s.g(8.0);
        }
        let room = bar[0] - left - s.g(10.0);
        let name = s.pen.fit_in(Family::Sans, &p.name, room, size);
        let (at, ink) = (s.at(left, y), s.ink(0.92));
        s.pen.write(s.scene, &name, at, Align::Start, size, ink);
        let middle = s.pen.capitals(s.p0.y + s.g(y), size);
        let share = if most > 0.0 {
            ((p.read + p.written) / most).sqrt()
        } else {
            0.0
        };
        let colors = [read, write].map(|c| s.faded(c));
        draw_bar(s, bar, middle, share, (p.read, p.written), colors);
    }
}

/// Why no program is listed, in the first one's line, `y` down.
fn note(s: &mut Sheet, y: f32, why: &str) {
    let (at, ink) = (s.at(s.left(), y), s.ink(0.4));
    s.pen.write(s.scene, why, at, Align::Start, s.g(10.0), ink);
}

/// A program's bar across `room`, its middle `middle` down, over a faint
/// track: filled to `share` of it, the bytes `read` in the first of
/// `colors` and then those `written` in the second, each as much of the
/// fill as of the bytes. Never shorter than its round ends, so that a
/// little shows as a dot, as a meter's does.
fn draw_bar(
    s: &mut Sheet,
    [x0, x1]: [f32; 2],
    middle: f32,
    share: f32,
    (read, written): (f32, f32),
    [first, second]: [Rgba; 2],
) {
    let r = s.g(BAR_THICK) / 2.0;
    let piece = |a: f32, b: f32, radii: [f32; 4], color: Rgba| RoundedRect {
        p0: Point::new(a, middle - r),
        p1: Point::new(b, middle + r),
        radii,
        color,
    };
    s.scene.push(piece(x0, x1, [r; 4], s.ink(0.05)));
    if share <= 0.0 {
        return;
    }
    let end = x0 + ((x1 - x0) * share.min(1.0)).max(2.0 * r);
    match (read > 0.0, written > 0.0) {
        (true, false) => s.scene.push(piece(x0, end, [r; 4], first)),
        (false, true) => s.scene.push(piece(x0, end, [r; 4], second)),
        _ => {
            let split = x0 + (end - x0) * read / (read + written);
            let split = split.clamp(x0 + r, end - r);
            s.scene.push(piece(x0, split, [r, 0.0, 0.0, r], first));
            s.scene.push(piece(split, end, [0.0, r, r, 0.0], second));
        }
    }
}
