//! The graphs on the widgets' panels and hovers, all in the traffic's look,
//! so that they read as one family.
//!
//! On a panel, a [`Graph`]: a faint frame with its scale along its left and
//! a faint line across at each mark, its times or its days' letters under
//! it, and with the pointer on it, the column under the pointer lit and the
//! others dim; [`readout`] writes the line under it, which tells the
//! graph's while and its peak, or what the lit column stands for. On a
//! hover, [`columns`]: the columns alone on a faint base line, scaled to
//! their own peak. Both are plain shapes, which the GPU draws, so that no
//! mask is kept for them.
//!
//! Every graph lays out its columns by one rule, so that graphs of
//! different paces look alike: its while in as many columns as fit at the
//! traffic's step, each standing for an equal stretch of it and as high as
//! the highest reading in it, so that a long while keeps its peaks.
//!
//! A panel's graph zooms, through its [`Zoom`]: the window of what its
//! widget keeps that it shows, which [`window`] reads.
//!
//! A graph takes shares of its height. A figure with no top of its own to
//! be a share of, as a time has none, gets a round one from [`ceiling`].

mod scale;
mod zoom;

use std::collections::VecDeque;
use std::ops::Range;
use std::time::Duration;

use renderer::{Point, Rgba, RoundedRect, Scene};

use super::sheet::{Sheet, inside};
use super::{Align, grown};
use crate::fonts::Face;

pub(crate) use scale::ceiling;
pub(crate) use zoom::{End, Span, View, Zoom};

/// At the shipped size, the least distance between two columns: the
/// traffic's, whose minute fits its frame a second a column.
const STEP: f32 = 3.5;
/// How deep the area under the columns is tinted, where a graph has one.
const WASH: f32 = 0.13;
/// How often a panel whose graph slides is drawn again: often enough that
/// its columns glide rather than step, as the traffic's do, and no more.
pub(crate) const SLIDE_EVERY: Duration = Duration::from_millis(100);
/// A column's width as a share of the distance between two.
const WIDTH: f32 = 0.6;
/// At the shipped size, the roundest a column's corners are: a narrow
/// column has round ends, as the traffic's, and a wide one, as a day on
/// the boots' graph, is a box with soft corners rather than a pill.
const ROUND: f32 = 1.0;
/// The most columns a hover's minute takes: two seconds each, which a
/// minute read every second or every two seconds fills evenly, so that the
/// system's, the GPU's and the traffic's hovers draw alike.
const HOVER_COLUMNS: usize = 30;
/// At the shipped size: the room the columns keep from the frame, and the
/// room between the scale's marks and the columns.
const INSIDE: f32 = 6.0;
const SCALE_GAP: f32 = 5.0;
/// At the shipped size, down from the frame's foot: the times' line, and
/// the line under them.
const TIMES: f32 = 8.0;
const UNDER: f32 = 24.0;
/// At the shipped size, the least room between two times' marks: about two
/// of their labels' widths, as "15s" set beside "now".
const APART: f32 = 26.0;
/// At the shipped size: the scale's and the times' text, and the line
/// under's.
const TINY: f32 = 7.5;
pub(crate) const SMALL: f32 = 9.5;
/// The share of its colour a column keeps while another is lit.
const DIM: f32 = 0.4;
/// At the shipped size, the strip that shows a zoomed graph's window in
/// what is kept: how far down from the frame's top it is, in the room the
/// columns keep from the frame, and how thick.
const STRIP: (f32, f32) = (1.5, 2.0);
/// At the shipped size, the Live button: how far in from the frame's right
/// and down from its top, and how wide and high.
const LIVE: (f32, f32) = (4.0, 8.0);
const LIVE_SIZE: (f32, f32) = (38.0, 16.0);

/// What a graph shows, oldest first, as shares of its height from 0 to 1,
/// which the caller has scaled; `None` where there was no reading.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Series<'a> {
    Single(&'a [Option<f32>]),
    /// Pairs on one scale, the first rising from the middle line and the
    /// second hanging from it, as the traffic's upload and download.
    Mirrored(&'a [Option<(f32, f32)>]),
}

impl Series<'_> {
    fn len(&self) -> usize {
        match self {
            Series::Single(v) => v.len(),
            Series::Mirrored(v) => v.len(),
        }
    }

    /// The highest of `readings`, the second 0 on a single series, or none
    /// where none of them is a reading.
    fn highest(&self, readings: Range<usize>) -> Option<(f32, f32)> {
        let share = |v: f32| v.clamp(0.0, 1.0);
        let most = |p: (f32, f32), q: (f32, f32)| (p.0.max(q.0), p.1.max(q.1));
        match self {
            Series::Single(v) => (v[readings].iter().flatten())
                .map(|&a| (share(a), 0.0))
                .reduce(most),
            Series::Mirrored(v) => (v[readings].iter().flatten())
                .map(|&(a, b)| (share(a), share(b)))
                .reduce(most),
        }
    }
}

/// What a graph has under its frame.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Under<'a> {
    /// The seconds the series spans, and how long before now its newest
    /// reading was, marked at round times before now.
    Times { span: f32, ago: f32 },
    /// A letter under each column, bright where it is `true` and under the
    /// lit column.
    Letters(&'a [(char, bool)]),
}

/// A panel's graph, on the frame it is given: the times and the line under
/// it fall [`TIMES`] and [`UNDER`] under the frame, so that a panel leaves
/// room for them there.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Graph<'a> {
    /// On the monitor, in logical pixels.
    pub frame: [Point; 2],
    pub series: Series<'a>,
    /// The scale's marks, each at a share of the height, with its label;
    /// on a mirrored graph, on both halves. The scale is as wide as the
    /// widest label.
    pub marks: &'a [(f32, &'a str)],
    pub under: Under<'a>,
    /// The series' colours, the second the lower half's on a mirrored
    /// graph, as the settings or the scheme give them.
    pub colors: [Rgba; 2],
    /// How far into the newest reading's while it is, from 0 to 1, on a
    /// graph whose columns slide, as the traffic's and the system's do while
    /// their panels show; none on one whose columns stand, as the boots',
    /// a day apart, and a zoomed window in the past. A column of several
    /// readings slides once over the while they take.
    pub shift: Option<f32>,
    /// A faint area under the columns, each as wide as its place, so that
    /// the graph's shape shows as a whole as well as column by column.
    pub wash: bool,
    /// The readings counted since they started, the newest the last of
    /// the series, which puts each reading in its column.
    pub taken: u64,
    /// Where a zoomed graph's window is in what its widget keeps: the strip
    /// along its top shows it while the panel has zoomed, and the Live
    /// button while it doesn't follow now.
    pub view: Option<View>,
}

/// Which of a graph's readings each of its columns stands for: `count`
/// columns for `places` readings, each an equal stretch of the while, the
/// newest at the right.
///
/// A reading's stretch comes from its count since the readings started,
/// not from its place back from the newest: counted from the newest, every
/// column would stand for other readings at each new one, and the graph
/// would jitter. So a column changes only while its own stretch fills, and
/// the graph steps left a column at a time. The readings before the oldest
/// whole stretch, fewer than a column's, are left out.
#[derive(Clone, Copy, Debug)]
struct Stretches {
    places: usize,
    count: usize,
    /// The count of the series' first place, which is negative where the
    /// series starts before the first reading.
    first: i64,
    /// The newest reading's stretch, the rightmost column's.
    newest: i64,
}

impl Stretches {
    /// For `places` readings, the newest the `taken`th counted, in `fit`
    /// columns, or one a reading where there are fewer.
    fn new(places: usize, taken: u64, fit: usize) -> Self {
        let count = fit.max(1).min(places);
        let (n, c) = (places as i64, count as i64);
        let newest = if count == 0 {
            0
        } else {
            ((taken as i64 - 1) * c).div_euclid(n)
        };
        Self {
            places,
            count,
            first: taken as i64 - n,
            newest,
        }
    }

    /// How far the newest stretch has come, `reading` of the way from its
    /// newest reading to the next: from 0 as its first reading is taken to 1
    /// as the next stretch starts. A sliding graph slides a column over that
    /// while, so that each column moves once, as a graph of a reading a
    /// column moves one over a reading's while; at each reading, it would
    /// move as many times as its column holds readings.
    fn slide(&self, reading: f32) -> f32 {
        let (n, c) = (self.places as i64, self.count as i64);
        if c >= n {
            return reading;
        }
        // The first count in stretch `s`, as in `readings`.
        let start = |s: i64| -(-s * n).div_euclid(c);
        let (first, next) = (start(self.newest), start(self.newest + 1));
        let newest = self.first + n - 1;
        (((newest - first) as f32 + reading) / (next - first).max(1) as f32).clamp(0.0, 1.0)
    }

    /// The places of the series that column `k` from the left stands for.
    fn readings(&self, k: usize) -> Range<usize> {
        let (n, c) = (self.places as i64, self.count as i64);
        let stretch = self.newest - (c - 1 - k as i64);
        // The first count in stretch `s`, the least `i` with
        // `i * c / n == s`.
        let start = |s: i64| (-(-s * n).div_euclid(c) - self.first).clamp(0, n) as usize;
        start(stretch)..start(stretch + 1)
    }
}

/// Where a graph's columns go in its frame: between `left` and `right`
/// across, from `top` to `bottom` down, `step` apart, `w` wide and their
/// corners at most `round`.
struct Plot {
    left: f32,
    right: f32,
    top: f32,
    bottom: f32,
    stretches: Stretches,
    step: f32,
    w: f32,
    round: f32,
    shift: Option<f32>,
}

impl Plot {
    fn new(s: &mut Sheet, graph: &Graph) -> Self {
        let [f0, f1] = graph.frame;
        let tiny = s.g(TINY);
        let widest = (graph.marks.iter())
            .map(|(_, label)| s.pen.width(label, tiny))
            .fold(0.0, f32::max);
        let inside = s.g(INSIDE);
        let (left, right) = (f0.x + inside + widest + s.g(SCALE_GAP), f1.x - inside);
        let room = (right - left).max(0.0);
        let places = graph.series.len();
        let stretches = Stretches::new(places, graph.taken, (room / s.g(STEP)) as usize);
        let shift = graph.shift.map(|reading| stretches.slide(reading));
        let step = match shift {
            // Every column, the one sliding out too, and a column's width
            // more, so that both ends stay inside the frame as they slide.
            Some(_) => room / (stretches.count as f32 + WIDTH),
            None => room / stretches.count.max(1) as f32,
        };
        Self {
            left,
            right,
            top: f0.y + inside,
            bottom: f1.y - inside,
            stretches,
            step,
            w: step * WIDTH,
            round: s.g(ROUND),
            shift,
        }
    }

    /// Where column `k` starts across.
    fn x(&self, k: usize) -> f32 {
        match self.shift {
            Some(shift) => self.left + (k as f32 + 1.0 - shift) * self.step,
            None => self.left + k as f32 * self.step + (self.step - self.w) / 2.0,
        }
    }

    /// The column under `x`, which on a sliding graph is never the one
    /// sliding out: its reading has left the graph's while.
    fn column_at(&self, x: f32) -> Option<usize> {
        let last = self.stretches.count.checked_sub(1)?;
        let k = match self.shift {
            Some(_) if last == 0 => return None,
            Some(shift) => ((x - self.left - self.w / 2.0) / self.step - 1.0 + shift)
                .round()
                .clamp(1.0, last as f32),
            None => ((x - self.left) / self.step)
                .floor()
                .clamp(0.0, last as f32),
        };
        Some(k as usize)
    }

    /// Where the time `ago` seconds before the series' newest reading is
    /// across, on a graph whose series spans `span` seconds. On a sliding
    /// graph, under the middle of the column that old as it stands once its
    /// second has begun, so that the times stay put as the columns slide
    /// past them.
    fn time_x(&self, ago: f32, span: f32) -> f32 {
        match self.shift {
            Some(_) => {
                let columns = self.stretches.count;
                let every = span / columns.saturating_sub(1).max(1) as f32;
                let at = columns as f32 - ago / every;
                self.left + at * self.step + self.w / 2.0
            }
            None => self.right - ago / span * (self.right - self.left),
        }
    }
}

impl Graph<'_> {
    /// Draws it on `s`, the column under `pointer` lit where the pointer
    /// is on the frame and the column has a reading. Returns the readings
    /// of the series the lit column stands for, for [`readout`] to tell.
    pub(crate) fn draw(&self, s: &mut Sheet, pointer: Option<Point>) -> Option<Range<usize>> {
        let [f0, f1] = self.frame;
        let color = s.ink(0.035);
        s.scene.push(RoundedRect {
            p0: f0,
            p1: f1,
            radii: [s.g(8.0); 4],
            color,
        });
        let p = Plot::new(s, self);
        let mirrored = matches!(self.series, Series::Mirrored(_));
        let (middle, half) = ((p.top + p.bottom) / 2.0, (p.bottom - p.top) / 2.0);
        let (tiny, faint, hair) = (s.g(TINY), s.ink(0.35), s.ink(0.045));

        let scale_x = p.left - s.g(SCALE_GAP);
        for &(share, label) in self.marks {
            // Half a pixel off the middle line, as the columns are.
            let ys = match self.series {
                Series::Single(_) => [Some(p.bottom - (p.bottom - p.top) * share), None],
                Series::Mirrored(_) if share <= 0.0 => [Some(middle), None],
                Series::Mirrored(_) => {
                    let dy = 0.5 + half * share;
                    [Some(middle - dy), Some(middle + dy)]
                }
            };
            for y in ys.into_iter().flatten() {
                if share > 0.0 {
                    s.scene
                        .push(rect(p.left, y - 0.5, p.right - p.left, 1.0, hair));
                }
                let at = Point::new(scale_x, y);
                s.pen.write(s.scene, label, at, Align::End, tiny, faint);
            }
        }

        if let Under::Times { span, ago } = self.under
            && span > 0.0
            && p.stretches.places > 0
        {
            let room = ((p.right - p.left) / s.g(APART)) as usize;
            let every = tick(span.round() as usize, room);
            let first = (ago / every as f32).ceil() as usize * every;
            let last = (ago + span).round() as usize;
            for t in (first..=last).step_by(every) {
                let back = t as f32 - ago;
                let x = p.time_x(back, span);
                let right = back < 0.5;
                if !right {
                    let (y, h) = (f0.y + s.g(4.0), f1.y - f0.y - s.g(8.0));
                    s.scene.push(rect(x - 0.5, y, 1.0, h, hair));
                }
                let align = if right { Align::End } else { Align::Middle };
                let at = Point::new(x, f1.y + s.g(TIMES));
                s.pen.write(s.scene, &time(t), at, align, tiny, faint);
            }
        }

        if let Some(view) = self.view.filter(|v| v.moved) {
            let (y, h) = (f0.y + s.g(STRIP.0), s.g(STRIP.1));
            let track = s.ink(0.06);
            s.scene.push(rect(p.left, y, p.right - p.left, h, track));
            let [a, b] = (view.within).map(|w| p.left + (p.right - p.left) * w.clamp(0.0, 1.0));
            // So that a short window of a long while still shows.
            let a = a.min(b - 2.0 * h).max(p.left);
            let shown = s.faded(s.pen.theme.primary);
            s.scene.push(column([a, y], [b - a, h], h, shown));
        }

        let live = self
            .view
            .filter(|v| !v.live)
            .map(|_| live_at(self.frame, |v| s.g(v)));
        let lit = pointer
            .filter(|at| (f0.x..f1.x).contains(&at.x) && (f0.y..f1.y).contains(&at.y))
            .filter(|&at| !live.is_some_and(|button| inside(button, at)))
            .and_then(|at| p.column_at(at.x))
            .filter(|&k| self.series.highest(p.stretches.readings(k)).is_some());
        if let Some(k) = lit {
            let band = s.ink(0.06);
            let x = p.x(k) - (p.step - p.w) / 2.0;
            s.scene.push(rect(x, p.top, p.step, p.bottom - p.top, band));
        }

        let base = if mirrored { middle } else { p.bottom };
        let ink = s.ink(0.1);
        s.scene
            .push(rect(p.left, base - 0.5, p.right - p.left, 1.0, ink));
        let columns = p.stretches.count;
        let last = columns.saturating_sub(1);
        for k in 0..columns {
            let Some((a, b)) = self.series.highest(p.stretches.readings(k)) else {
                continue;
            };
            let mut fade = s.fade;
            if lit.is_some_and(|l| l != k) {
                fade *= DIM;
            }
            // So that a column neither pops in at the right nor out at the
            // left as they slide: by how far they have slid, which for a
            // column of several readings is not how far the next reading
            // has come, or the newest would fade in again at each of them.
            if let Some(shift) = p.shift {
                fade *= match k {
                    k if k == last => shift,
                    0 => 1.0 - shift,
                    _ => 1.0,
                };
            }
            let [upper, lower] = self.colors.map(|c| c.faded(fade));
            let x = p.x(k);
            let (w, round) = (p.w, p.round);
            if self.wash {
                let [up, down] = self.colors.map(|c| c.faded(WASH * fade));
                let wx = x - (p.step - w) / 2.0;
                if mirrored {
                    let (ha, hb) = (half * a, half * b);
                    s.scene.push(rect(wx, middle - 0.5 - ha, p.step, ha, up));
                    s.scene.push(rect(wx, middle + 0.5, p.step, hb, down));
                } else {
                    let h = (p.bottom - p.top) * a;
                    s.scene.push(rect(wx, p.bottom - h, p.step, h, up));
                }
            }
            if mirrored {
                if a > 0.0 {
                    let h = half * a;
                    (s.scene).push(column([x, middle - 0.5 - h], [w, h], round, upper));
                }
                if b > 0.0 {
                    (s.scene).push(column([x, middle + 0.5], [w, half * b], round, lower));
                }
            } else if a > 0.0 {
                let h = (p.bottom - p.top) * a;
                (s.scene).push(column([x, p.bottom - h], [w, h], round, upper));
            }
        }

        if let Under::Letters(letters) = self.under {
            for (k, &(letter, bright)) in letters.iter().enumerate().take(columns) {
                let a = if bright || lit == Some(k) { 0.85 } else { 0.35 };
                let (x, ink) = (p.x(k) + p.w / 2.0, s.ink(a));
                let at = Point::new(x, f1.y + s.g(TIMES));
                s.pen
                    .write(s.scene, &letter.to_string(), at, Align::Middle, tiny, ink);
            }
        }

        if let Some([b0, b1]) = live {
            let fill = s.faded(s.pen.theme.primary);
            s.scene.push(RoundedRect {
                p0: b0,
                p1: b1,
                radii: [(b1.y - b0.y) / 2.0; 4],
                color: fill,
            });
            let middle = Point::new((b0.x + b1.x) / 2.0, (b0.y + b1.y) / 2.0);
            let on = s.faded(s.pen.theme.surface);
            (s.pen).write(s.scene, "Live", middle, Align::Middle, s.g(9.5), on);
        }
        lit.map(|k| p.stretches.readings(k))
    }

    /// Where its columns go across, from the left to the right, which a
    /// zoom finds the moment under the pointer by.
    pub(crate) fn across(&self, s: &mut Sheet) -> [f32; 2] {
        let p = Plot::new(s, self);
        [p.left, p.right]
    }
}

/// The Live button on a zoomed graph's `frame`, at the bar's text `size`,
/// a pill at its top right, as both the graph draws it and a press finds
/// it.
pub(crate) fn live_button(frame: [Point; 2], size: f32) -> [Point; 2] {
    live_at(frame, |v| grown(size, v))
}

fn live_at([f0, f1]: [Point; 2], g: impl Fn(f32) -> f32) -> [Point; 2] {
    let (x1, y0) = (f1.x - g(LIVE.0), f0.y + g(LIVE.1));
    [
        Point::new(x1 - g(LIVE_SIZE.0), y0),
        Point::new(x1, y0 + g(LIVE_SIZE.1)),
    ]
}

/// The line under the graph on `frame`, [`UNDER`] under it: `said` at its
/// left, faint, then past a dot `after`, where there is any, as the program
/// the disks name; and `values` at its right, after "peak" while `peak`,
/// which a graph says while no column is lit. Each of `after` and `values`
/// is in its colour, as the settings or the scheme give it, and in `face`.
pub(crate) fn readout(
    s: &mut Sheet,
    [f0, f1]: [Point; 2],
    said: &str,
    after: &[(String, Rgba)],
    values: &[(String, Rgba)],
    face: Face,
    peak: bool,
) {
    let (small, faint) = (s.g(SMALL), s.ink(0.4));
    let y = readout_end(s, [f0, f1]).y;
    s.pen.write(
        s.scene,
        said,
        Point::new(f0.x, y),
        Align::Start,
        small,
        faint,
    );
    if !after.is_empty() {
        let mut x = f0.x + s.pen.width(said, small) + s.g(4.0);
        (s.pen).write(s.scene, "·", Point::new(x, y), Align::Start, small, faint);
        x += s.pen.width("·", small) + s.g(4.0);
        for (text, color) in after {
            let ink = s.faded(*color);
            (s.pen).write_in(
                face,
                s.scene,
                text,
                Point::new(x, y),
                Align::Start,
                small,
                ink,
            );
            x += s.pen.width_in(face, text, small) + s.g(6.0);
        }
    }
    let mut x = f1.x;
    for (k, (text, color)) in values.iter().enumerate().rev() {
        let ink = s.faded(*color);
        s.pen.write_in(
            face,
            s.scene,
            text,
            Point::new(x, y),
            Align::End,
            small,
            ink,
        );
        let gap = if k > 0 { 8.0 } else { 6.0 };
        x -= s.pen.width_in(face, text, small) + s.g(gap);
    }
    if peak {
        s.pen
            .write(s.scene, "peak", Point::new(x, y), Align::End, small, faint);
    }
}

/// Where [`readout`] sets the end of its values, for a value drawn
/// another way than as text, at [`SMALL`].
pub(crate) fn readout_end(s: &Sheet, [_, f1]: [Point; 2]) -> Point {
    Point::new(f1.x, f1.y + s.g(UNDER))
}

/// The `places` readings that end at the `end`th counted, oldest first, of
/// `kept`, whose newest is the `taken`th: `None` for those before the first
/// and those let go of, and for any past the newest.
pub(crate) fn window<T: Clone>(
    kept: &VecDeque<T>,
    taken: u64,
    places: usize,
    end: u64,
) -> Vec<Option<T>> {
    let oldest = (taken + 1).saturating_sub(kept.len() as u64);
    let first = end as i64 + 1 - places as i64;
    (first..first + places as i64)
        .map(|count| {
            let at = u64::try_from(count).ok()?.checked_sub(oldest)?;
            kept.get(at as usize).cloned()
        })
        .collect()
}

/// The while a graph's window spans, `span` seconds that end `ago` seconds
/// before now, as the line under it tells it: "last 5 min", or "12 min to
/// 7 min ago".
pub(crate) fn spanned(span: f32, ago: f32) -> String {
    if ago < 0.5 {
        format!("last {}", lasting(span))
    } else {
        format!("{} to {} ago", lasting(ago + span), lasting(ago))
    }
}

/// `seconds` as a while: "60 s", "2.5 min", "15 min". Under ten minutes
/// to the half minute, so that a notch of the zoom changes what it says.
fn lasting(seconds: f32) -> String {
    let minutes = seconds / 60.0;
    match seconds.round() as u64 {
        s if s < 120 => format!("{s} s"),
        s if s < 600 => format!("{} min", (minutes * 2.0).round() / 2.0),
        _ => format!("{} min", minutes.round()),
    }
}

/// How long ago a reading `seconds` old was, as the line under a graph
/// tells it.
pub(crate) fn ago(seconds: f32) -> String {
    match seconds.round() as u64 {
        0 => "now".to_owned(),
        a if a >= 120 => format!("{} min ago", a / 60),
        a => format!("{a} s ago"),
    }
}

/// `values`, the places of a hover's last minute, oldest first and `None`
/// before the first reading, the newest the `taken`th counted, as columns
/// in `color` across `rect`, laid out as a panel's graph's are with the
/// step grown with the hover's text, `size`. The highest column reaches
/// the top, on a base line in `base` along the foot. Fewer than two
/// readings draw nothing.
pub(crate) fn columns(
    scene: &mut Scene,
    (values, taken): (&[Option<f32>], u64),
    [p0, p1]: [Point; 2],
    color: Rgba,
    base: Rgba,
    size: f32,
) {
    let Some((highs, step)) = hover_stretches(values, taken, p1.x - p0.x, size, f32::max) else {
        return;
    };
    scene.push(rect(p0.x, p1.y - 1.0, p1.x - p0.x, 1.0, base));
    let peak = highs.iter().flatten().copied().fold(0.0, f32::max);
    if peak <= 0.0 {
        return;
    }
    let (w, round) = (step * WIDTH, grown(size, ROUND));
    for (k, high) in highs.into_iter().enumerate() {
        let h = (p1.y - p0.y) * high.unwrap_or(0.0) / peak;
        if h > 0.0 {
            let x = p0.x + k as f32 * step + (step - w) / 2.0;
            scene.push(column([x, p1.y - h], [w, h], round, color));
        }
    }
}

/// As [`columns`], for pairs on one scale, as the traffic's panel draws its
/// upload and download: the first in `colors[0]` rising from a middle line
/// in `base` across `rect`, the second in `colors[1]` hanging from it, the
/// highest of either reaching its edge.
pub(crate) fn mirrored_columns(
    scene: &mut Scene,
    (pairs, taken): (&[Option<(f32, f32)>], u64),
    [p0, p1]: [Point; 2],
    colors: [Rgba; 2],
    base: Rgba,
    size: f32,
) {
    let most = |p: (f32, f32), q: (f32, f32)| (p.0.max(q.0), p.1.max(q.1));
    let Some((highs, step)) = hover_stretches(pairs, taken, p1.x - p0.x, size, most) else {
        return;
    };
    let (middle, half) = ((p0.y + p1.y) / 2.0, (p1.y - p0.y) / 2.0);
    scene.push(rect(p0.x, middle - 0.5, p1.x - p0.x, 1.0, base));
    let peak = (highs.iter().flatten()).fold(0.0, |m: f32, &(a, b)| m.max(a).max(b));
    if peak <= 0.0 {
        return;
    }
    let (w, round) = (step * WIDTH, grown(size, ROUND));
    for (k, high) in highs.into_iter().enumerate() {
        let Some((a, b)) = high else {
            continue;
        };
        let x = p0.x + k as f32 * step + (step - w) / 2.0;
        let (up, down) = ((half - 0.5) * a / peak, (half - 0.5) * b / peak);
        if up > 0.0 {
            scene.push(column([x, middle - 0.5 - up], [w, up], round, colors[0]));
        }
        if down > 0.0 {
            scene.push(column([x, middle + 0.5], [w, down], round, colors[1]));
        }
    }
}

/// The highest of `values`, each joined by `most`, in each of as many
/// stretches of them as fit across `room` at the hover's text `size`, the
/// newest the `taken`th counted, and the step from one to the next; none
/// for fewer than two readings, which make no columns.
fn hover_stretches<T: Copy>(
    values: &[Option<T>],
    taken: u64,
    room: f32,
    size: f32,
    most: impl Fn(T, T) -> T,
) -> Option<(Vec<Option<T>>, f32)> {
    if values.iter().flatten().count() < 2 {
        return None;
    }
    let room = room.max(0.0);
    let fit = ((room / grown(size, STEP)) as usize).min(HOVER_COLUMNS);
    let stretches = Stretches::new(values.len(), taken, fit);
    let highs = (0..stretches.count)
        .map(|k| {
            (values[stretches.readings(k)].iter().flatten())
                .copied()
                .reduce(&most)
        })
        .collect();
    Some((highs, room / stretches.count as f32))
}

/// Every how many seconds a graph that spans `span` marks its times, with
/// `room` for as many gaps between them: as often as leaves six marks at
/// the most, on a round number.
fn tick(span: usize, room: usize) -> usize {
    [
        5, 10, 15, 30, 60, 120, 300, 600, 900, 1800, 3600, 10800, 21600,
    ]
    .into_iter()
    .find(|t| span / t <= room.min(5))
    .unwrap_or(21600)
}

/// A time under a graph, `ago` seconds before now: "now", "15s", "5m",
/// "50m15s", "6h". A window zoomed in far back marks every few seconds of a
/// time long ago, which in seconds alone would read as "3015s"; a day,
/// as the battery's spans, marks hours, which in minutes would read as
/// "720m". Whole hours only from three on, so that a graph of seconds
/// zoomed out to two hours keeps its marks in minutes.
fn time(ago: usize) -> String {
    match ago {
        0 => "now".to_owned(),
        a if a >= 3 * 3600 && a % 3600 == 0 => format!("{}h", a / 3600),
        a if a >= 120 && a % 60 == 0 => format!("{}m", a / 60),
        a if a >= 120 => format!("{}m{}s", a / 60, a % 60),
        a => format!("{a}s"),
    }
}

/// A line across or down, or a band, `w` by `h` from `(x, y)`.
fn rect(x: f32, y: f32, w: f32, h: f32, color: Rgba) -> RoundedRect {
    RoundedRect {
        p0: Point::new(x, y),
        p1: Point::new(x + w, y + h),
        radii: [0.0; 4],
        color,
    }
}

/// A column, `w` by `h` from `(x, y)`, its corners as round as its width
/// or height allows, up to `round`.
fn column([x, y]: [f32; 2], [w, h]: [f32; 2], round: f32, color: Rgba) -> RoundedRect {
    RoundedRect {
        radii: [(w.min(h) / 2.0).min(round); 4],
        ..rect(x, y, w, h, color)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fonts::{Family, SHIPPED};
    use crate::testing::with_pen;
    use crate::theme::Theme;

    const SHARES: [(f32, &str); 3] = [(0.0, "0"), (0.5, "50%"), (1.0, "100%")];

    /// The series' colours, apart from each other and from the scheme's
    /// text, so that the columns can be told from the rest.
    fn colors() -> [Rgba; 2] {
        [Rgba::from_hex(0xd9665a, 1.0), Rgba::from_hex(0x5a9fd9, 1.0)]
    }

    /// A graph of `series` on a frame `w` by 80 from the corner, with the
    /// system's scale and no slide, its newest reading the `taken`th.
    fn graph(w: f32, series: Series, taken: u64) -> Graph {
        Graph {
            frame: [Point::new(0.0, 0.0), Point::new(w, 80.0)],
            series,
            marks: &SHARES,
            under: Under::Times {
                span: series.len() as f32,
                ago: 0.0,
            },
            colors: colors(),
            shift: None,
            wash: false,
            taken,
            view: None,
        }
    }

    /// The traffic's graph of `seconds`, sliding `shift`.
    fn traffic(seconds: &[Option<(f32, f32)>], shift: f32) -> Graph<'_> {
        Graph {
            shift: Some(shift),
            ..graph(300.0, Series::Mirrored(seconds), seconds.len() as u64)
        }
    }

    /// `graph` drawn at the shipped size, with the pointer at `pointer`, as
    /// a panel draws it: the scene, the readings it lit, and where its
    /// columns go.
    fn drawn(graph: &Graph, pointer: Option<Point>) -> (Scene, Option<Range<usize>>, Plot) {
        with_pen(|pen| {
            let mut scene = Scene::new();
            let mut s = Sheet::new(&mut scene, pen, Point::new(0.0, 0.0), SHIPPED, 1.0);
            let plot = Plot::new(&mut s, graph);
            let lit = graph.draw(&mut s, pointer);
            (scene, lit, plot)
        })
    }

    /// A column as it was drawn.
    #[derive(Debug, PartialEq)]
    struct Column {
        at: [Point; 2],
        round: f32,
        color: Rgba,
    }

    /// The shapes of `scene` in either of [`colors`], at any opacity: the
    /// columns, in the order they were drawn.
    fn columns_of(scene: &Scene) -> Vec<Column> {
        let hue = |c: Rgba| (c.r, c.g, c.b);
        (scene.shapes.iter())
            .filter(|s| colors().iter().any(|&c| hue(c) == hue(s.color())))
            .filter_map(|s| {
                let sdf = s.sdf()?;
                Some(Column {
                    at: s.bounds(),
                    round: sdf.radii[0],
                    color: s.color(),
                })
            })
            .collect()
    }

    /// The middle of column `k` across, half way down the frame.
    fn on(plot: &Plot, k: usize) -> Point {
        Point::new(plot.x(k) + plot.w / 2.0, 40.0)
    }

    /// The lines of text `scene` wrote, each its colour and its box.
    fn texts(scene: &Scene) -> Vec<(Rgba, [Point; 2])> {
        (scene.shapes.iter())
            .filter(|s| s.coverage().is_some())
            .map(|s| (s.color(), s.bounds()))
            .collect()
    }

    fn near(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-3
    }

    #[test]
    fn a_graph_has_as_many_columns_as_fit_at_the_step_but_no_more_than_its_readings() {
        let few = vec![Some(0.5); 20];
        let (scene, _, plot) = drawn(&graph(300.0, Series::Single(&few), 20), None);
        assert_eq!(plot.stretches.count, 20);
        assert_eq!(columns_of(&scene).len(), 20);
        let many = vec![Some(0.5); 600];
        let (scene, _, plot) = drawn(&graph(300.0, Series::Single(&many), 600), None);
        let fit = ((plot.right - plot.left) / STEP) as usize;
        assert!(fit < 600, "{fit}");
        assert_eq!(plot.stretches.count, fit);
        assert_eq!(columns_of(&scene).len(), fit);
        assert!(plot.step >= STEP, "{}", plot.step);
    }

    /// So that a long while keeps its peaks, however few columns it has.
    #[test]
    fn a_column_stands_for_the_highest_of_its_readings() {
        let mut values = vec![Some(0.1); 600];
        values[300] = Some(0.9);
        values[420] = Some(1.5);
        let (scene, _, plot) = drawn(&graph(300.0, Series::Single(&values), 600), None);
        let tall = plot.bottom - plot.top;
        let heights: Vec<f32> = (columns_of(&scene).iter())
            .map(|c| (c.at[1].y - c.at[0].y) / tall)
            .collect();
        let count = |share: f32| heights.iter().filter(|&&h| near(h, share)).count();
        assert_eq!(count(0.9), 1);
        assert_eq!(count(1.0), 1, "a reading past the top fills it");
        assert_eq!(count(0.1), heights.len() - 2, "{heights:?}");
    }

    /// The CPU read every 2 s over 600 s and the GPU every second over a
    /// minute, on tiles of one width.
    #[test]
    fn graphs_of_different_paces_on_one_width_draw_the_same_columns() {
        let cpu = vec![Some(0.5); 300];
        let gpu = vec![Some(0.5); 60];
        let (cpu, _, plot) = drawn(&graph(150.0, Series::Single(&cpu), 1000), None);
        let (gpu, ..) = drawn(&graph(150.0, Series::Single(&gpu), 400), None);
        assert!(plot.stretches.count < 60, "{}", plot.stretches.count);
        assert_eq!(columns_of(&cpu), columns_of(&gpu));
    }

    /// Each column stands for the same readings, by their count, until the
    /// graph steps left a column, and only the newest fills.
    #[test]
    fn a_column_keeps_its_readings_as_new_ones_come() {
        let counts = |taken: u64| -> Vec<Range<i64>> {
            let s = Stretches::new(300, taken, 33);
            (0..s.count)
                .map(|k| s.readings(k))
                .map(|r| s.first + r.start as i64..s.first + r.end as i64)
                .collect()
        };
        for taken in 300..400 {
            let (before, after) = (counts(taken), counts(taken + 1));
            let (newest, rest) = after.split_last().unwrap();
            for r in rest {
                assert!(before.contains(r), "{taken}: {r:?} in {before:?}");
            }
            assert_eq!(newest.end, taken as i64 + 1, "the newest reading's");
            let last = before.last().unwrap();
            assert!(newest.start == last.start || newest.start == last.end);
        }
    }

    /// Right after the start: a column a reading at the right where they
    /// are a column each, and one column at the right where they are
    /// several, never readings spread across the frame.
    #[test]
    fn readings_fill_from_the_right_and_the_while_before_the_first_is_empty() {
        let mut values = vec![None; 60];
        values[57..].fill(Some(0.5));
        let (scene, _, plot) = drawn(&graph(300.0, Series::Single(&values), 3), None);
        assert_eq!(plot.stretches.count, 60);
        let shown = columns_of(&scene);
        assert_eq!(shown.len(), 3);
        for (c, k) in shown.iter().zip(57..) {
            assert!(near(c.at[0].x, plot.x(k)), "{c:?} as column {k}");
            assert!(near(c.at[1].x - c.at[0].x, plot.w));
        }
        let mut values = vec![None; 600];
        values[597..].fill(Some(0.5));
        let (scene, _, plot) = drawn(&graph(300.0, Series::Single(&values), 3), None);
        let shown = columns_of(&scene);
        assert_eq!(shown.len(), 1);
        assert!(near(shown[0].at[0].x, plot.x(plot.stretches.count - 1)));
    }

    /// A wide column, as a day of the boots', is a box with soft corners,
    /// on a panel and on a hover.
    #[test]
    fn no_corner_is_rounder_than_a_pixel() {
        let days = vec![Some(0.5); 14];
        let (scene, ..) = drawn(&graph(300.0, Series::Single(&days), 14), None);
        let shown = columns_of(&scene);
        assert_eq!(shown.len(), 14);
        for c in shown {
            assert!(c.at[1].x - c.at[0].x > 8.0, "{c:?}");
            assert!(c.round > 0.0 && c.round <= ROUND, "{c:?}");
        }
        let mut scene = Scene::new();
        let rect = [Point::new(0.0, 0.0), Point::new(200.0, 30.0)];
        let (color, base) = (colors()[0], colors()[1].alpha(0.1));
        columns(
            &mut scene,
            (&[Some(1.0), Some(0.5)], 2),
            rect,
            color,
            base,
            SHIPPED,
        );
        let shown: Vec<_> = columns_of(&scene)
            .into_iter()
            .filter(|c| c.color == color)
            .collect();
        assert_eq!(shown.len(), 2);
        for c in shown {
            assert!(c.round > 0.0 && c.round <= ROUND, "{c:?}");
        }
    }

    /// While a column is a second, they slide a place a second; once each
    /// stands for several, a place over the seconds those take, so that a
    /// column moves once over its while rather than once a reading.
    #[test]
    fn a_column_slides_a_place_over_the_while_its_readings_take() {
        let at = |g: Graph| -> Vec<f32> {
            let (scene, ..) = drawn(&g, None);
            columns_of(&scene).iter().map(|c| c.at[0].x).collect()
        };
        let minute = vec![Some((0.5, 0.5)); 61];
        assert_ne!(at(traffic(&minute, 0.2)), at(traffic(&minute, 0.7)));
        let (_, _, plot) = drawn(&traffic(&minute, 0.2), None);
        assert_eq!(plot.shift, Some(0.2));
        let longer = vec![Some((0.5, 0.5)); 301];
        assert_ne!(at(traffic(&longer, 0.2)), at(traffic(&longer, 0.7)));
        let plot = |reading| drawn(&traffic(&longer, reading), None).2;
        let (a, b) = (plot(0.2).shift.unwrap(), plot(0.7).shift.unwrap());
        let per_column = 301.0 / plot(0.2).stretches.count as f32;
        assert!(per_column > 2.0, "{per_column}");
        // Half a reading takes it half a reading's share of its while on.
        let moved = (b - a) * per_column;
        assert!((moved - 0.5).abs() < 0.2, "{a} {b} {per_column}");
    }

    /// On a band as wide as its step and as high as the frame inside.
    #[test]
    fn the_column_under_the_pointer_is_lit_and_the_rest_dim() {
        let values: Vec<_> = (0..20).map(|k| Some(0.2 + k as f32 / 40.0)).collect();
        let g = graph(300.0, Series::Single(&values), 20);
        let (_, _, plot) = drawn(&g, None);
        let (scene, lit, _) = drawn(&g, Some(on(&plot, 7)));
        assert_eq!(lit, Some(7..8));
        let full = colors()[0];
        for (k, c) in columns_of(&scene).iter().enumerate() {
            let color = if k == 7 { full } else { full.faded(DIM) };
            assert_eq!(c.color, color, "{k}");
            assert!(k == 7 || c.color.a < full.a, "{k} dims");
        }
        let band = Theme::builtin().on_surface.alpha(0.06);
        let bands: Vec<_> = (scene.shapes.iter())
            .filter(|s| s.color() == band)
            .map(|s| s.bounds())
            .collect();
        let x = plot.x(7) - (plot.step - plot.w) / 2.0;
        let lit = [
            Point::new(x, plot.top),
            Point::new(x + plot.step, plot.bottom),
        ];
        assert_eq!(bands, [lit]);
    }

    /// Nor off the frame, nor on a column without a reading.
    #[test]
    fn without_the_pointer_no_column_is_lit() {
        let mut values = vec![Some(0.5); 20];
        values[3] = None;
        let g = graph(300.0, Series::Single(&values), 20);
        let (scene, lit, plot) = drawn(&g, None);
        assert_eq!(lit, None);
        let shown = columns_of(&scene);
        assert_eq!(shown.len(), 19);
        assert!(shown.iter().all(|c| c.color == colors()[0]));
        let under = Point::new(on(&plot, 5).x, 90.0);
        assert_eq!(drawn(&g, Some(under)).1, None, "under the frame");
        assert_eq!(drawn(&g, Some(on(&plot, 3))).1, None, "no reading there");
        assert_eq!(drawn(&g, Some(on(&plot, 5))).1, Some(5..6));
    }

    #[test]
    fn the_times_mark_six_times_at_the_most_on_round_seconds() {
        assert_eq!(tick(20, 10), 5);
        assert_eq!(tick(60, 10), 15);
        assert_eq!(tick(90, 10), 30);
        assert_eq!(tick(300, 10), 60);
        for span in [20, 45, 60, 120, 200, 300, 600, 3600] {
            assert!(span / tick(span, 10) < 6, "{span}");
        }
        assert_eq!(tick(60, 2), 30, "fewer, where their labels would meet");
        assert_eq!(
            [0, 15, 90, 120, 300, 3015].map(time),
            ["now", "15s", "90s", "2m", "5m", "50m15s"]
        );
    }

    #[test]
    fn the_scale_is_as_wide_as_its_widest_mark() {
        let values = vec![Some(0.5); 20];
        let left = |marks: &[(f32, &str)]| {
            let g = Graph {
                marks,
                ..graph(300.0, Series::Single(&values), 20)
            };
            drawn(&g, None).2.left
        };
        let widest = |marks: &[(f32, &str)]| {
            (marks.iter())
                .map(|(_, label)| with_pen(|pen| pen.width(label, TINY)))
                .fold(0.0, f32::max)
        };
        let hours = [(0.0, "0"), (0.5, "12h"), (1.0, "24h")];
        let rates = [(0.0, "0"), (0.5, "3.8M"), (1.0, "7.5M")];
        for marks in [&SHARES[..], &hours, &rates] {
            assert!(near(left(marks), INSIDE + widest(marks) + SCALE_GAP));
        }
        assert!(left(&SHARES) > left(&hours));
    }

    /// The while and the peaks, or what the lit column was: its words at
    /// the left, its values at the right in their colours, and "peak"
    /// before them only while no column is lit.
    #[test]
    fn the_line_under_says_peak_until_a_column_is_lit() {
        let frame = [Point::new(0.0, 0.0), Point::new(300.0, 80.0)];
        let [up, down] = colors();
        let values = [("1.0 MB/s".to_owned(), up), ("2.0 MB/s".to_owned(), down)];
        let written = |said: &str, peak| {
            with_pen(|pen| {
                let mut scene = Scene::new();
                let mut s = Sheet::new(&mut scene, pen, Point::new(0.0, 0.0), SHIPPED, 1.0);
                readout(&mut s, frame, said, &[], &values, Family::Sans.into(), peak);
                texts(&scene)
            })
        };
        let faint = Theme::builtin().on_surface.alpha(0.4);
        let peak = written("last 60 s", true);
        let colors: Vec<_> = peak.iter().map(|t| t.0).collect();
        assert_eq!(colors, [faint, down, up, faint]);
        let [said, second, first, word] = [0, 1, 2, 3].map(|k| peak[k].1);
        assert!(said[0].x < 1.5, "at the left: {said:?}");
        assert!(
            (second[1].x - 300.0).abs() < 1.5,
            "at the right: {second:?}"
        );
        assert!(first[1].x < second[0].x && word[1].x < first[0].x);
        for (_, [a, b]) in &peak {
            assert!(
                ((a.y + b.y) / 2.0 - (80.0 + UNDER)).abs() < 2.0,
                "{a:?} {b:?}"
            );
        }
        let lit = written("12 s ago", false);
        assert_eq!(
            lit.iter().map(|t| t.0).collect::<Vec<_>>(),
            [faint, down, up]
        );
    }

    /// What a graph says of its lit column beyond the time, as the program
    /// the disks name, after a faint dot, each in its colour, the column's
    /// values staying at the right; and with nothing to say, no dot.
    #[test]
    fn the_line_under_names_what_follows_the_time_past_a_dot() {
        let frame = [Point::new(0.0, 0.0), Point::new(300.0, 80.0)];
        let [up, down] = colors();
        let white = Rgba::from_hex(0xffffff, 1.0);
        let values = [("1.0 MB/s".to_owned(), up), ("2.0 MB/s".to_owned(), down)];
        let after = [
            ("cargo".to_owned(), white),
            ("129M".to_owned(), up),
            ("64M".to_owned(), down),
        ];
        let written = |after: &[(String, Rgba)]| {
            with_pen(|pen| {
                let mut scene = Scene::new();
                let mut s = Sheet::new(&mut scene, pen, Point::new(0.0, 0.0), SHIPPED, 1.0);
                readout(
                    &mut s,
                    frame,
                    "34 s ago",
                    after,
                    &values,
                    Family::Sans.into(),
                    false,
                );
                texts(&scene)
            })
        };
        let faint = Theme::builtin().on_surface.alpha(0.4);
        let named = written(&after);
        let colors: Vec<_> = named.iter().map(|t| t.0).collect();
        assert_eq!(colors, [faint, faint, white, up, down, down, up]);
        let [said, dot, name, read, wrote] = [0, 1, 2, 3, 4].map(|k| named[k].1);
        for [left, right] in [[said, dot], [dot, name], [name, read], [read, wrote]] {
            assert!(left[1].x < right[0].x, "{left:?} before {right:?}");
        }
        assert!(wrote[1].x < named[6].1[0].x, "short of the values");
        let bare = written(&[]);
        assert_eq!(bare.len(), 3, "the time and the values alone");
        assert_eq!(bare[1..], named[5..]);
    }

    #[test]
    fn ago_says_seconds_then_minutes() {
        assert_eq!(ago(0.2), "now");
        assert_eq!(ago(12.0), "12 s ago");
        assert_eq!(ago(119.0), "119 s ago");
        assert_eq!(ago(300.0), "5 min ago");
    }

    /// Under ten minutes to the half minute, so that a notch of the zoom
    /// changes what it says.
    #[test]
    fn the_line_under_tells_the_window_s_while_counted_from_now() {
        assert_eq!(spanned(60.0, 0.0), "last 60 s");
        assert_eq!(spanned(300.0, 0.2), "last 5 min");
        assert_eq!(spanned(150.0, 0.0), "last 2.5 min");
        assert_eq!(spanned(300.0, 420.0), "12 min to 7 min ago");
        assert_eq!(spanned(44.0, 30.0), "74 s to 30 s ago");
        assert_eq!(spanned(1800.0, 1800.0), "60 min to 30 min ago");
    }

    /// Readings that are their own counts, from the 11th to the 100th, as
    /// a widget keeps them once it has let go of the first ten.
    fn kept() -> VecDeque<u64> {
        (11..=100).collect()
    }

    /// As a graph that follows now shows them.
    #[test]
    fn a_window_that_ends_at_the_newest_holds_the_last_readings_and_pads_the_start() {
        assert_eq!(
            window(&kept(), 100, 3, 100),
            [Some(98), Some(99), Some(100)]
        );
        let first: VecDeque<u64> = [1].into();
        assert_eq!(window(&first, 1, 3, 1), [None, None, Some(1)]);
    }

    #[test]
    fn a_window_in_the_past_ends_at_its_count() {
        assert_eq!(window(&kept(), 100, 3, 50), [Some(48), Some(49), Some(50)]);
        assert_eq!(window(&kept(), 100, 2, 11), [None, Some(11)]);
    }

    /// As a window frozen for longer than its widget keeps shows it.
    #[test]
    fn a_window_older_than_what_is_kept_is_empty_there() {
        assert_eq!(
            window(&kept(), 100, 4, 12),
            [None, None, Some(11), Some(12)]
        );
        assert_eq!(window(&kept(), 100, 3, 5), [None; 3]);
    }

    /// At round times before now rather than before the window's newest
    /// reading: a window that ends 290 s ago marks 300 s, 315 s and on,
    /// its newest reading 10 s short of the first mark.
    #[test]
    fn the_times_under_a_window_in_the_past_count_from_now() {
        let values = vec![Some(0.5); 60];
        let marked = |ago: f32| {
            let g = Graph {
                under: Under::Times { span: 60.0, ago },
                ..graph(300.0, Series::Single(&values), 1000)
            };
            let (scene, _, plot) = drawn(&g, None);
            let hair = Theme::builtin().on_surface.alpha(0.045);
            let mut lines: Vec<f32> = (scene.shapes.iter())
                .filter(|s| s.color() == hair)
                .map(|s| s.bounds())
                .filter(|[a, b]| b.y - a.y > 1.0)
                .map(|[a, b]| (a.x + b.x) / 2.0)
                .collect();
            lines.sort_by(f32::total_cmp);
            let labels = (texts(&scene).iter())
                .filter(|(_, [a, _])| a.y > 80.0)
                .count();
            let at = move |back: f32| plot.right - back / 60.0 * (plot.right - plot.left);
            (lines, labels, at)
        };
        let (lines, labels, at) = marked(290.0);
        assert_eq!(labels, 4);
        let want = [55.0, 40.0, 25.0, 10.0].map(at);
        assert_eq!(lines.len(), 4, "{lines:?}");
        for (x, want) in lines.iter().zip(want) {
            assert!(near(*x, want), "{lines:?} {want}");
        }
        // Following now, "now" at the right takes no line.
        let (lines, labels, at) = marked(0.0);
        assert_eq!(labels, 5);
        let want = [60.0, 45.0, 30.0, 15.0].map(at);
        assert_eq!(lines.len(), 4, "{lines:?}");
        for (x, want) in lines.iter().zip(want) {
            assert!(near(*x, want), "{lines:?} {want}");
        }
    }

    /// In the accent: the strip, only while the view isn't the one the
    /// panel opened with, at least twice as long as it is thick; and the
    /// Live button, only while the view doesn't follow now, which lights
    /// no column under it.
    #[test]
    fn the_strip_shows_the_window_in_what_is_kept() {
        let values = vec![Some(0.5); 60];
        let accent = Theme::builtin().primary;
        let frame = [Point::new(0.0, 0.0), Point::new(300.0, 80.0)];
        let shown = |within, live, moved, pointer| {
            let view = Some(View {
                within,
                live,
                moved,
            });
            let g = Graph {
                view,
                ..graph(300.0, Series::Single(&values), 1000)
            };
            let (scene, lit, plot) = drawn(&g, pointer);
            let boxes: Vec<[Point; 2]> = (scene.shapes.iter())
                .filter(|s| s.color() == accent)
                .map(|s| s.bounds())
                .collect();
            (boxes, lit, plot)
        };
        let (boxes, ..) = drawn(&graph(300.0, Series::Single(&values), 1000), None);
        assert!(!boxes.shapes.iter().any(|s| s.color() == accent));
        let (boxes, ..) = shown([0.99, 1.0], true, false, None);
        assert!(boxes.is_empty(), "as it opened");

        let (boxes, _, plot) = shown([0.25, 0.5], false, true, None);
        let room = plot.right - plot.left;
        let strip = [
            Point::new(plot.left + 0.25 * room, STRIP.0),
            Point::new(plot.left + 0.5 * room, STRIP.0 + STRIP.1),
        ];
        let live = live_button(frame, SHIPPED);
        assert_eq!(boxes, [strip, live]);

        let (boxes, ..) = shown([0.9999, 1.0], true, true, None);
        assert_eq!(boxes.len(), 1, "no Live button while it follows now");
        let [a, b] = boxes[0];
        assert!(
            near(b.x, plot.right) && near(b.x - a.x, 2.0 * STRIP.1),
            "{a:?} {b:?}"
        );

        let [b0, b1] = live;
        let on = Point::new((b0.x + b1.x) / 2.0, (b0.y + b1.y) / 2.0);
        assert_eq!(shown([0.25, 0.5], false, true, Some(on)).1, None);
        assert!(shown([0.25, 0.5], true, true, Some(on)).1.is_some());
    }

    /// The first series rises from the middle line and the second hangs
    /// from it, on one scale, half a pixel off the line either way.
    #[test]
    fn a_mirrored_graph_hangs_its_second_series_from_the_middle() {
        let seconds = vec![Some((0.5, 1.0)); 20];
        let (scene, _, plot) = drawn(&graph(300.0, Series::Mirrored(&seconds), 20), None);
        let (middle, half) = (
            (plot.top + plot.bottom) / 2.0,
            (plot.bottom - plot.top) / 2.0,
        );
        let [up, down] = colors();
        let shown = columns_of(&scene);
        let (ups, downs): (Vec<_>, Vec<_>) = shown.iter().partition(|c| c.color == up);
        assert_eq!((ups.len(), downs.len()), (20, 20));
        for c in ups {
            assert!(near(c.at[1].y, middle - 0.5) && near(c.at[1].y - c.at[0].y, half * 0.5));
        }
        for c in downs {
            assert_eq!(c.color, down);
            assert!(near(c.at[0].y, middle + 0.5) && near(c.at[1].y - c.at[0].y, half));
        }
    }

    /// Under a still pointer, the next column comes under it as they
    /// slide left.
    #[test]
    fn a_sliding_graph_lights_the_column_under_the_pointer_as_it_moves() {
        let minute = vec![Some((0.5, 0.5)); 61];
        for shift in [0.1, 0.5, 0.9] {
            let g = traffic(&minute, shift);
            let (_, _, plot) = drawn(&g, None);
            for k in (1..61).step_by(6) {
                assert_eq!(
                    drawn(&g, Some(on(&plot, k))).1,
                    Some(k..k + 1),
                    "{shift} {k}"
                );
            }
        }
        let (_, _, plot) = drawn(&traffic(&minute, 0.1), None);
        let still = Some(on(&plot, 30));
        assert_eq!(drawn(&traffic(&minute, 0.1), still).1, Some(30..31));
        assert_eq!(drawn(&traffic(&minute, 0.9), still).1, Some(31..32));
    }

    /// Its second has left the graph's while.
    #[test]
    fn the_column_sliding_out_is_never_lit() {
        let minute = vec![Some((0.5, 0.5)); 61];
        let g = traffic(&minute, 0.3);
        let (_, _, plot) = drawn(&g, None);
        assert_eq!(drawn(&g, Some(on(&plot, 0))).1, Some(1..2));
        assert_eq!(drawn(&g, Some(Point::new(1.0, 40.0))).1, Some(1..2));
        assert_eq!(drawn(&g, Some(Point::new(299.0, 40.0))).1, Some(60..61));
    }

    /// Under each day's column its weekday's letter, today's bright, and
    /// the lit day's too.
    #[test]
    fn the_day_letters_stand_under_their_columns_today_bright() {
        let hours: Vec<_> = (0..14).map(|k| Some(k as f32 / 14.0)).collect();
        let letters: Vec<_> = ("MTWTFSSMTWTFSS".chars().enumerate())
            .map(|(k, c)| (c, k == 13))
            .collect();
        let g = Graph {
            marks: &[(0.0, "0"), (0.5, "12h"), (1.0, "24h")],
            under: Under::Letters(&letters),
            ..graph(300.0, Series::Single(&hours), 14)
        };
        let ink = |a| Theme::builtin().on_surface.alpha(a);
        let written = |pointer| {
            let (scene, lit, plot) = drawn(&g, pointer);
            let under: Vec<_> = (texts(&scene).into_iter())
                .filter(|(_, [a, _])| a.y > 80.0)
                .collect();
            (under, lit, plot)
        };
        let (under, _, plot) = written(None);
        assert_eq!(under.len(), 14);
        for (k, (color, [a, b])) in under.iter().enumerate() {
            let middle = plot.x(k) + plot.w / 2.0;
            assert!(((a.x + b.x) / 2.0 - middle).abs() < 1.5, "{k}: {a:?} {b:?}");
            assert!(((a.y + b.y) / 2.0 - (80.0 + TIMES)).abs() < 2.0);
            assert_eq!(*color, ink(if k == 13 { 0.85 } else { 0.35 }), "{k}");
        }
        let (under, lit, _) = written(Some(on(&plot, 4)));
        assert_eq!(lit, Some(4..5));
        let bright: Vec<_> = (under.iter().enumerate())
            .filter(|(_, (c, _))| *c == ink(0.85))
            .map(|(k, _)| k)
            .collect();
        assert_eq!(bright, [4, 13]);
    }

    /// The hover's columns alone, the highest at the box's top, on a base
    /// line along its foot.
    #[test]
    fn a_hover_s_columns_reach_the_top_at_the_window_s_peak() {
        let values: Vec<_> = (0..30).map(|k| Some(0.1 + (k % 5) as f32 * 0.05)).collect();
        let rect = [Point::new(10.0, 20.0), Point::new(166.0, 51.0)];
        let [color, base] = colors();
        let base = base.alpha(0.08);
        let mut scene = Scene::new();
        columns(&mut scene, (&values, 30), rect, color, base, 12.0);
        let shown: Vec<_> = (columns_of(&scene).into_iter())
            .filter(|c| c.color == color)
            .collect();
        assert_eq!(shown.len(), 30);
        let top = shown
            .iter()
            .map(|c| c.at[0].y)
            .fold(f32::INFINITY, f32::min);
        assert!(near(top, 20.0), "{top}");
        for (c, v) in shown.iter().zip(values.iter().flatten()) {
            assert!(near(c.at[1].y, 51.0));
            assert!(near(c.at[1].y - c.at[0].y, 31.0 * v / 0.3), "{c:?} for {v}");
        }
        let line: Vec<_> = (scene.shapes.iter())
            .filter(|s| s.color() == base)
            .map(|s| s.bounds())
            .collect();
        assert_eq!(line, [[Point::new(10.0, 50.0), Point::new(166.0, 51.0)]]);
    }

    #[test]
    fn fewer_than_two_readings_draw_no_columns() {
        let rect = [Point::new(0.0, 0.0), Point::new(156.0, 31.0)];
        let mut one = vec![None; 30];
        one[29] = Some(0.5);
        for values in [vec![], vec![None; 30], one] {
            let mut scene = Scene::new();
            let [color, base] = colors();
            columns(&mut scene, (&values, 1), rect, color, base, 12.0);
            assert!(scene.shapes.is_empty(), "{values:?}");
        }
    }

    /// Two readings of a minute read every 2 s, right after the start:
    /// the last two of its thirty places, not two halves of the box.
    #[test]
    fn a_hover_with_two_readings_draws_two_narrow_columns_at_its_right() {
        let mut values = vec![None; 30];
        values[28] = Some(0.2);
        values[29] = Some(0.4);
        let rect = [Point::new(0.0, 0.0), Point::new(156.0, 31.0)];
        let mut scene = Scene::new();
        let color = colors()[0];
        columns(&mut scene, (&values, 2), rect, color, colors()[1], 12.0);
        let shown: Vec<_> = (columns_of(&scene).into_iter())
            .filter(|c| c.color == color)
            .collect();
        let step = 156.0 / 30.0;
        assert_eq!(shown.len(), 2);
        for (c, k) in shown.iter().zip([28.0, 29.0]) {
            assert!(
                near(c.at[0].x, k * step + step * (1.0 - WIDTH) / 2.0),
                "{c:?}"
            );
            assert!(near(c.at[1].x - c.at[0].x, step * WIDTH));
        }
    }

    /// A minute read every second or every 2 s takes thirty, where fewer
    /// don't fit.
    #[test]
    fn a_hover_s_minute_takes_thirty_columns_at_the_most() {
        let count = |places: usize, w: f32| {
            let values = vec![Some(0.5); places];
            let rect = [Point::new(0.0, 0.0), Point::new(w, 31.0)];
            let mut scene = Scene::new();
            let color = colors()[0];
            columns(&mut scene, (&values, 600), rect, color, colors()[1], 12.0);
            columns_of(&scene)
                .iter()
                .filter(|c| c.color == color)
                .count()
        };
        assert_eq!(count(60, 600.0), HOVER_COLUMNS);
        assert_eq!(count(30, 600.0), HOVER_COLUMNS);
        assert_eq!(count(60, 156.0), HOVER_COLUMNS);
        let fit = (54.0 / grown(12.0, STEP)) as usize;
        assert!(fit < HOVER_COLUMNS);
        assert_eq!(count(60, 54.0), fit, "the simple form's box");
    }
}
