//! The outline of what tonish draws on a monitor as points along it, for
//! what runs along the border's line: the frame's inside, round the bar,
//! and round every card that hangs from either.
//!
//! The outline is walked rather than worked out: every shape gives the
//! distance to its own edge, the nearest of them all is the distance to
//! the outline, and the walk follows the line where that distance is the
//! same. A formula for each shape would need one for the liquid between a
//! card and its edge, which has none, and one more for every shape to come.

use renderer::{Point, Shape};

/// How far apart the points lie along the outline, in tonish's pixels.
const STEP: f32 = 2.0;

/// How far outside the shapes the walk keeps. Outside them all, the nearest
/// of their distances is the distance to them together; inside, it is only
/// that to the nearest edge of any one, and where two overlap or meet,
/// their edges inside each other would lead the walk astray.
const OUT: f32 = 0.5;

/// The shortest step the walk takes, and the least it has to end outside
/// the shapes by.
const SHORTEST: f32 = 0.1;

/// Half the way between the two places the distance's slope is taken from:
/// a shorter one would be lost in the rounding of a distance worked out
/// thousands of pixels from the monitor's far corner.
const SLOPE: f32 = 0.5;

/// The most points of an outline, some five times round a monitor 3840 by
/// 2160: a walk that takes more has lost the outline.
const MOST: usize = 32_000;

/// A monitor's outline: the middle of the border's line, as points
/// `STEP` apart in the order a clock's hand goes round, in tonish's
/// pixels on the monitor, and how far along it each lies.
///
/// What of the outline lies off the monitor is left out, as round a bar that
/// hangs from the monitor's edge without a frame: the track is then in
/// runs, each from one edge of the monitor to another, with no way between
/// them.
#[derive(Clone, Debug, PartialEq)]
pub struct Track {
    points: Vec<Point>,
    /// How far along the track each point lies, from its start. Each run
    /// starts as far along as the one before it ends.
    along: Vec<f32>,
    /// Where each run starts among the points.
    runs: Vec<usize>,
    /// Whether it ends where it starts, with every point on the monitor.
    closed: bool,
}

/// A stretch of a [`Track`] behind a head on it: its points from the end
/// nearer the head, and how much of the way from the head to the stretch's
/// far end is left at each of its two ends, from 1 at the head to 0.
#[derive(Clone, Debug, PartialEq)]
pub struct Stretch {
    pub points: Vec<Point>,
    pub left: [f32; 2],
}

impl Track {
    /// Walks the outline of `shapes` together, starting at the place on it
    /// nearest `from`, and gives the middle of a line `border` wide that
    /// lies inside it, on a monitor `screen` large. `None` where `from`
    /// leads to no outline, or none of it is on the monitor.
    pub fn walk(
        shapes: &[&dyn Shape],
        from: Point,
        border: f32,
        screen: (f32, f32),
    ) -> Option<Self> {
        let distance = |p: Point| {
            (shapes.iter())
                .filter(|s| {
                    // Far from its box, a shape is far from the outline,
                    // and its distance, the liquid's above all, is the
                    // slowest part of the walk.
                    let [p0, p1] = s.bounds();
                    let near = 2.0 * STEP;
                    p.x > p0.x - near && p.x < p1.x + near && p.y > p0.y - near && p.y < p1.y + near
                })
                .map(|s| s.distance(p))
                .fold(f32::INFINITY, f32::min)
        };
        // The way out of the shapes at `p`.
        let out = |p: Point| {
            let slope = |dx: f32, dy: f32| {
                distance(Point::new(p.x + dx, p.y + dy)) - distance(Point::new(p.x - dx, p.y - dy))
            };
            let (gx, gy) = (slope(SLOPE, 0.0), slope(0.0, SLOPE));
            let length = gx.hypot(gy);
            (length.is_finite() && length > 1e-3).then_some((gx / length, gy / length))
        };
        // `p` put onto the line the walk keeps to, down the slope, and
        // whether it lay on the line to the last bit, as it does along a
        // straight side. No turn moves it then, so the slope, which is four
        // distances a turn and most of the walk's time, is not taken there:
        // one walk of a frame on a monitor 1920 by 1080 asks for 17,663
        // distances, and with the slope taken at every turn for 61,544,
        // counted on an Intel Core Ultra 7 155U. Whether that place has a
        // slope at all is left to whoever takes the slope there next.
        let onto = |mut p: Point, turns: usize| {
            for _ in 0..turns {
                let off = distance(p) - OUT;
                if off == 0.0 {
                    return Some((p, true));
                }
                let (gx, gy) = out(p)?;
                p = Point::new(p.x - off * gx, p.y - off * gy);
            }
            ((distance(p) - OUT).abs() < 0.25).then_some((p, false))
        };
        let (first, _) = onto(from, 8)?;
        let inward = OUT + border / 2.0;
        let mut points = Vec::new();
        let mut at = first;
        loop {
            let (gx, gy) = out(at)?;
            points.push(Point::new(at.x - inward * gx, at.y - inward * gy));
            // With the shapes on the left and the way out of them on the
            // right, the walk goes round the monitor as a clock's hand.
            // Where the outline turns into the shapes, a whole step ends
            // inside them, where the nearest of their distances is no
            // longer the distance to them together: a shorter one, until
            // it ends outside.
            let mut step = STEP;
            let next = loop {
                let next = Point::new(at.x + step * gy, at.y - step * gx);
                if distance(next) > SHORTEST || step < SHORTEST {
                    break next;
                }
                step /= 2.0;
            };
            let (to, unsloped) = onto(next, 3)?;
            at = to;
            let round = points.len() > 4 && (at.x - first.x).hypot(at.y - first.y) < 0.75 * STEP;
            if round {
                // The walk ends here, where no next point takes the slope:
                // without one, a place has no outline to be on.
                if unsloped {
                    out(at)?;
                }
                break;
            }
            if points.len() > MOST {
                return None;
            }
        }
        Self::on_monitor(points, screen)
    }

    /// The track through `points`, which go round and end where they
    /// start, cut to a monitor `screen` large.
    fn on_monitor(points: Vec<Point>, (w, h): (f32, f32)) -> Option<Self> {
        let on = |p: &Point| p.x >= 0.0 && p.x <= w && p.y >= 0.0 && p.y <= h;
        let apart = |a: Point, b: Point| (b.x - a.x).hypot(b.y - a.y);
        let n = points.len();
        // From the first point on the monitor after one off it, so that no
        // run is cut in two by where the walk happened to start.
        let Some(start) = (0..n).find(|&i| on(&points[i]) && !on(&points[(i + n - 1) % n])) else {
            if !points.first().is_some_and(on) {
                return None;
            }
            // Round to its start again, so that the way from the last
            // point to the first is a part of it as any other.
            let mut along = Vec::with_capacity(n + 1);
            let mut total = 0.0;
            for i in 0..n {
                along.push(total);
                total += apart(points[i], points[(i + 1) % n]);
            }
            along.push(total);
            let mut points = points;
            points.push(points[0]);
            return Some(Self {
                points,
                along,
                runs: vec![0],
                closed: true,
            });
        };
        let mut track = Self {
            points: Vec::new(),
            along: Vec::new(),
            runs: Vec::new(),
            closed: false,
        };
        let mut total = 0.0;
        let mut last: Option<Point> = None;
        for p in (0..n).map(|i| points[(start + i) % n]) {
            if !on(&p) {
                last = None;
                continue;
            }
            match last {
                Some(q) => total += apart(q, p),
                None => track.runs.push(track.points.len()),
            }
            track.points.push(p);
            track.along.push(total);
            last = Some(p);
        }
        Some(track)
    }

    /// How long it is, in tonish's pixels.
    pub fn length(&self) -> f32 {
        self.along.last().copied().unwrap_or(0.0)
    }

    /// Whether it ends where it starts. One in runs does not: what runs
    /// along it leaves the monitor at the end of a run and comes back onto
    /// it at the start of the next.
    pub fn closed(&self) -> bool {
        self.closed
    }

    /// The track from `from` to `to` along it, `from` the lesser, as one
    /// line of points for each run it crosses, each point with how far
    /// along it lies, with the two ends put between the points they fall
    /// between.
    fn between(&self, from: f32, to: f32) -> Vec<Vec<(Point, f32)>> {
        let mut lines = Vec::new();
        for (r, &start) in self.runs.iter().enumerate() {
            let end = self.runs.get(r + 1).copied().unwrap_or(self.points.len());
            let (points, along) = (&self.points[start..end], &self.along[start..end]);
            let (Some(&a0), Some(&a1)) = (along.first(), along.last()) else {
                continue;
            };
            let (from, to) = (from.max(a0), to.min(a1));
            if to <= from {
                continue;
            }
            // The place `a` along the run, between the two points round it.
            let place = |a: f32| {
                let i = along.partition_point(|&v| v <= a).clamp(1, along.len() - 1);
                let (v0, v1) = (along[i - 1], along[i]);
                let t = if v1 > v0 { (a - v0) / (v1 - v0) } else { 0.0 };
                let (p, q) = (points[i - 1], points[i]);
                Point::new(p.x + (q.x - p.x) * t, p.y + (q.y - p.y) * t)
            };
            let mut line = vec![(place(from), from)];
            let inside = |a: &f32| *a > from && *a < to;
            line.extend(
                (points.iter().zip(along))
                    .filter(|(_, a)| inside(a))
                    .map(|(p, a)| (*p, *a)),
            );
            line.push((place(to), to));
            lines.push(line);
        }
        lines
    }

    /// What of the track lies within `length` behind a head `head` along
    /// it that runs `forward`, the way the points go, or against it: one
    /// stretch, or more where the head has come round past the track's
    /// start with its tail still before its end, or a run ends between the
    /// two. From the head's end.
    pub fn behind(&self, head: f32, length: f32, forward: bool) -> Vec<Stretch> {
        let whole = self.length();
        if whole <= 0.0 || length <= 0.0 {
            return Vec::new();
        }
        let (head, length) = (head.rem_euclid(whole), length.min(whole));
        // Each part of the way back from the head that lies on the track
        // without passing its start: where along the track it begins and
        // ends, and how far behind the head it begins.
        let parts = if forward {
            let first = (head, (head - length).max(0.0), 0.0);
            let over = length - head;
            [
                Some(first),
                (over > 0.0).then_some((whole, whole - over, head)),
            ]
        } else {
            let first = (head, (head + length).min(whole), 0.0);
            let over = head + length - whole;
            [
                Some(first),
                (over > 0.0).then_some((0.0, over, whole - head)),
            ]
        };
        let mut stretches: Vec<Stretch> = Vec::new();
        let mut joins = false;
        for (begin, end, gone) in parts.into_iter().flatten() {
            let mut lines = self.between(begin.min(end), begin.max(end));
            if forward {
                lines.reverse();
                lines.iter_mut().for_each(|line| line.reverse());
            }
            let left = |a: f32| 1.0 - (gone + (a - begin).abs()) / length;
            for (i, line) in lines.into_iter().enumerate() {
                let (Some(&(_, a0)), Some(&(_, a1))) = (line.first(), line.last()) else {
                    continue;
                };
                let points = line.iter().map(|(p, _)| *p);
                // Round a closed track, the way on past its start is the
                // same line.
                match stretches.last_mut() {
                    Some(before) if joins && i == 0 && self.closed => {
                        before.points.extend(points.skip(1));
                        before.left[1] = left(a1);
                    }
                    _ => stretches.push(Stretch {
                        points: points.collect(),
                        left: [left(a0), left(a1)],
                    }),
                }
            }
            joins = true;
        }
        stretches
    }
}

#[cfg(test)]
mod tests {
    use std::f32::consts::TAU;

    use renderer::shapes::{Joined, Rim};
    use renderer::{Rgba, RoundedRect};

    use super::*;

    const SCREEN: (f32, f32) = (1920.0, 1080.0);

    /// The line's width in these tests, whose middle lies 1 inside the
    /// outline.
    const BORDER: f32 = 2.0;

    fn rounded(p0: (f32, f32), p1: (f32, f32), radius: f32) -> RoundedRect {
        RoundedRect {
            p0: Point::new(p0.0, p0.1),
            p1: Point::new(p1.0, p1.1),
            radii: [radius; 4],
            color: Rgba::from_hex(0, 1.0),
        }
    }

    fn walked(shapes: &[&dyn Shape], from: (f32, f32)) -> Track {
        Track::walk(shapes, Point::new(from.0, from.1), BORDER, SCREEN).expect("an outline")
    }

    /// 400 by 300, its corners rounded by 20, away from the monitor's edges.
    fn rounded_box() -> RoundedRect {
        rounded((100.0, 100.0), (500.0, 400.0), 20.0)
    }

    /// A bar 1500 long that hangs 40 deep from the monitor's top edge and
    /// reaches past it, as one without a frame does.
    fn hung_bar() -> RoundedRect {
        rounded((200.0, -20.0), (1700.0, 40.0), 10.0)
    }

    /// A frame 8 wide round the monitor, with a bar 1320 long and 40 deep
    /// joined into its top.
    fn frame_with_its_bar() -> Rim {
        let outer = [Point::new(0.0, 0.0), Point::new(SCREEN.0, SCREEN.1)];
        Rim {
            outer,
            inner: [
                Point::new(8.0, 8.0),
                Point::new(SCREEN.0 - 8.0, SCREEN.1 - 8.0),
            ],
            radii: [16.0; 4],
            joined: Some(Joined {
                p0: Point::new(300.0, 0.0),
                p1: Point::new(1620.0, 40.0),
                radii: [0.0, 0.0, 12.0, 12.0],
                blend: 8.0,
            }),
            inset: 0.0,
            stroke: 0.0,
            soft: 0.0,
            clip: outer,
            color: Rgba::from_hex(0, 1.0),
        }
    }

    /// `shape`, but for a stretch of it where the distance is that of the
    /// walk's line everywhere, so that it has no slope there and no outline
    /// to be on.
    struct Flat {
        shape: RoundedRect,
        over: [Point; 2],
    }

    impl Shape for Flat {
        fn bounds(&self) -> [Point; 2] {
            self.shape.bounds()
        }

        fn color(&self) -> Rgba {
            self.shape.color()
        }

        fn distance(&self, p: Point) -> f32 {
            let [p0, p1] = self.over;
            if p.x > p0.x && p.x < p1.x && p.y > p0.y && p.y < p1.y {
                OUT
            } else {
                self.shape.distance(p)
            }
        }
    }

    /// The walk with the slope taken at every turn onto the line, whether
    /// the point lies on the line or not: the track `Track::walk` has to
    /// give, to the last bit.
    fn with_every_slope(
        shapes: &[&dyn Shape],
        from: Point,
        border: f32,
        screen: (f32, f32),
    ) -> Option<Track> {
        let distance = |p: Point| {
            (shapes.iter())
                .filter(|s| {
                    let [p0, p1] = s.bounds();
                    let near = 2.0 * STEP;
                    p.x > p0.x - near && p.x < p1.x + near && p.y > p0.y - near && p.y < p1.y + near
                })
                .map(|s| s.distance(p))
                .fold(f32::INFINITY, f32::min)
        };
        let out = |p: Point| {
            let slope = |dx: f32, dy: f32| {
                distance(Point::new(p.x + dx, p.y + dy)) - distance(Point::new(p.x - dx, p.y - dy))
            };
            let (gx, gy) = (slope(SLOPE, 0.0), slope(0.0, SLOPE));
            let length = gx.hypot(gy);
            (length.is_finite() && length > 1e-3).then_some((gx / length, gy / length))
        };
        let onto = |mut p: Point, turns: usize| {
            for _ in 0..turns {
                let (gx, gy) = out(p)?;
                let off = distance(p) - OUT;
                p = Point::new(p.x - off * gx, p.y - off * gy);
            }
            ((distance(p) - OUT).abs() < 0.25).then_some(p)
        };
        let first = onto(from, 8)?;
        let inward = OUT + border / 2.0;
        let mut points = Vec::new();
        let mut at = first;
        loop {
            let (gx, gy) = out(at)?;
            points.push(Point::new(at.x - inward * gx, at.y - inward * gy));
            let mut step = STEP;
            let next = loop {
                let next = Point::new(at.x + step * gy, at.y - step * gx);
                if distance(next) > SHORTEST || step < SHORTEST {
                    break next;
                }
                step /= 2.0;
            };
            at = onto(next, 3)?;
            let round = points.len() > 4 && (at.x - first.x).hypot(at.y - first.y) < 0.75 * STEP;
            if round {
                break;
            }
            if points.len() > MOST {
                return None;
            }
        }
        Track::on_monitor(points, screen)
    }

    fn long(points: &[Point]) -> f32 {
        (points.windows(2))
            .map(|p| (p[1].x - p[0].x).hypot(p[1].y - p[0].y))
            .sum()
    }

    /// The middle of its line is a box 1 smaller on every side, its
    /// corners rounded by 19.
    #[test]
    fn round_a_rounded_box_the_track_is_as_long_as_its_perimeter() {
        let track = walked(&[&rounded_box()], (300.0, 401.0));
        let perimeter = 2.0 * (398.0 + 298.0) - 8.0 * 19.0 + TAU * 19.0;
        assert!(
            (track.length() - perimeter).abs() < 4.0,
            "{}",
            track.length()
        );
        assert!(track.closed());
        assert_eq!(track.points.first(), track.points.last());
    }

    #[test]
    fn every_point_lies_on_the_edge_to_a_tenth_of_a_pixel() {
        let shape = rounded_box();
        let track = walked(&[&shape], (300.0, 401.0));
        assert!(track.points.len() > 600, "{}", track.points.len());
        for p in &track.points {
            let off = shape.distance(*p) + BORDER / 2.0;
            assert!(off.abs() < 0.1, "{p:?} is {off} off");
        }
    }

    /// A card 200 wide and 200 deep under a bar: its bottom is as long as
    /// what it covers of the bar's.
    #[test]
    fn a_card_open_from_the_bar_lengthens_the_track_by_its_two_sides() {
        let bar = rounded((100.0, 100.0), (900.0, 140.0), 0.0);
        let card = rounded((400.0, 130.0), (600.0, 340.0), 0.0);
        let alone = walked(&[&bar], (300.0, 99.0));
        let with = walked(&[&bar, &card], (300.0, 99.0));
        let more = with.length() - alone.length();
        assert!((more - 400.0).abs() < 8.0, "{more}");
        assert!(with.closed());
        let lowest = with.points.iter().map(|p| p.y).fold(0.0, f32::max);
        assert!((lowest - 339.0).abs() < 1.0, "{lowest}");
    }

    #[test]
    fn a_bar_without_a_frame_has_an_open_track_between_its_ends_on_the_edge() {
        let track = walked(&[&hung_bar()], (950.0, 41.0));
        assert!(!track.closed());
        assert_eq!(track.runs, [0]);
        let (first, last) = (track.points[0], track.points[track.points.len() - 1]);
        let mut ends = [first, last];
        ends.sort_by(|a, b| a.x.total_cmp(&b.x));
        for (end, x) in ends.iter().zip([201.0, 1699.0]) {
            assert!((end.x - x).abs() < 0.2, "{end:?}");
            assert!((0.0..=STEP).contains(&end.y), "{end:?}");
        }
        // Down one side, along the bottom and up the other, round two
        // corners of 9.
        let whole = 2.0 * 39.0 + 1498.0 - 2.0 * (2.0 - TAU / 4.0) * 9.0;
        assert!((track.length() - whole).abs() < 6.0, "{}", track.length());
    }

    #[test]
    fn a_square_corner_is_walked_round_and_not_past() {
        let shape = rounded((100.0, 100.0), (300.0, 250.0), 0.0);
        let track = walked(&[&shape], (200.0, 251.0));
        assert!(track.closed());
        let perimeter = 2.0 * (198.0 + 148.0);
        assert!(
            (track.length() - perimeter).abs() < 12.0,
            "{}",
            track.length()
        );
        for p in &track.points {
            let d = shape.distance(*p);
            assert!((-1.1..=0.1).contains(&d), "{p:?} is {d} from the edge");
        }
    }

    #[test]
    fn a_point_on_the_line_is_kept_without_its_slope_and_the_track_is_the_same() {
        let (boxed, frame, bar) = (rounded_box(), frame_with_its_bar(), hung_bar());
        let cases: [(&dyn Shape, (f32, f32)); 3] = [
            (&boxed, (300.0, 401.0)),
            (&frame, (960.0, 1071.0)),
            (&bar, (950.0, 41.0)),
        ];
        for (shape, from) in cases {
            let from = Point::new(from.0, from.1);
            let track = Track::walk(&[shape], from, BORDER, SCREEN).expect("an outline");
            assert!(track.points.len() > 600, "{}", track.points.len());
            let reference = with_every_slope(&[shape], from, BORDER, SCREEN);
            assert!(Some(track) == reference, "from {from:?}");
        }
    }

    /// The walk comes round to its start along the box's bottom, and ends
    /// 1.2 before it, on the flat stretch. The point lies on the line
    /// there, so its slope is left out on the way, and only the walk's end
    /// asks for it.
    #[test]
    fn a_place_without_an_outline_still_gives_no_track() {
        let flat = Flat {
            shape: rounded_box(),
            over: [Point::new(298.5, 399.0), Point::new(300.0, 402.0)],
        };
        let from = Point::new(300.0, 400.5);
        assert_eq!(Track::walk(&[&flat], from, BORDER, SCREEN), None);
        assert_eq!(with_every_slope(&[&flat], from, BORDER, SCREEN), None);
    }

    /// A tail 50 long behind a head 10 past the track's start.
    #[test]
    fn a_tail_past_the_start_goes_on_round_a_closed_track_and_comes_in_at_the_end_of_an_open_one() {
        let closed = walked(&[&rounded_box()], (300.0, 401.0));
        for forward in [true, false] {
            let head = if forward {
                10.0
            } else {
                closed.length() - 10.0
            };
            let stretches = closed.behind(head, 50.0, forward);
            assert_eq!(stretches.len(), 1, "one line past the start");
            let s = &stretches[0];
            assert!((long(&s.points) - 50.0).abs() < 0.5, "{}", long(&s.points));
            assert!((s.left[0] - 1.0).abs() < 1e-3 && s.left[1].abs() < 1e-3);
        }
        let open = walked(&[&hung_bar()], (950.0, 41.0));
        let stretches = open.behind(10.0, 50.0, true);
        assert_eq!(stretches.len(), 2, "off one end and in at the other");
        let (head, tail) = (&stretches[0], &stretches[1]);
        assert!((long(&head.points) - 10.0).abs() < 0.5);
        assert!((long(&tail.points) - 40.0).abs() < 0.5);
        assert!((head.left[0] - 1.0).abs() < 1e-3 && (head.left[1] - 0.8).abs() < 1e-3);
        assert!((tail.left[0] - 0.8).abs() < 1e-3 && tail.left[1].abs() < 1e-3);
        assert!(open.behind(10.0, 0.0, true).is_empty());
    }
}
