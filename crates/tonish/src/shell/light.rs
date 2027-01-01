//! The lights that run round the border's line, as `border_light` sets
//! them: streaks with fading tails, at an even speed along each monitor's
//! [`Track`], its outline.
//!
//! A light is drawn by the surface it is over, cut to that surface, rather
//! than on a surface of its own as large as the monitor, which would hold
//! three buffers of the monitor's size and have the compositor blend the
//! whole screen at every frame. Only the surfaces a light is over ask for
//! frames, and one a light has left is drawn once more, without it. While a
//! monitor's popup shows, it draws all of that monitor's lights: it lies
//! over every other surface, and the outline runs round its cards.

use std::time::{Duration, Instant};

use engine::{On, OutputId, Paint};
use renderer::shapes::Rim;
use renderer::{Point, Rgba, Scene, Shape, Streak};
use tracing::debug;

use super::{Monitor, Piece, Shell};
use crate::config::Config;
use crate::frame::Frame;
use crate::hang::{self, Edges};
use crate::theme::Theme;
use crate::track::{Stretch, Track};

/// Why a monitor's lights stand still.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Why {
    Battery,
    Fullscreen,
    Gamemode,
}

/// What a monitor's outline without its cards is walked from, by which a
/// change of it is told: the monitor's size, its frame, and its bar's box
/// and edges.
type Laid = ((f32, f32), Option<Frame>, Option<([Point; 2], Edges)>);

/// The lights of one monitor.
#[derive(Debug)]
pub(super) struct Light {
    /// How far along the track the first light's head was at `since`. The
    /// lights keep their places by this, from the track's start, so that a
    /// card that opens, which lengthens the track, moves none of them but
    /// those past the card.
    at: f32,
    since: Instant,
    /// The length of the track last drawn along, in which `at` is kept.
    length: f32,
    /// Why they stand still, if they do: nothing of them is drawn then.
    why: Option<Why>,
    /// The monitor's outline without its cards, and what it was walked
    /// from.
    fixed: Option<(Laid, Option<Track>)>,
    /// The outline round the cards on its popup, and which cards those
    /// were, kept while none of them moves.
    round: Option<(Vec<u64>, Option<Track>)>,
}

impl Light {
    fn new(now: Instant) -> Self {
        Self {
            at: 0.0,
            since: now,
            length: 0.0,
            why: None,
            fixed: None,
            round: None,
        }
    }

    /// How far along the track the first light's head is at `now`.
    fn head(&self, c: &Config, now: Instant) -> f32 {
        let run = match self.why {
            Some(_) => 0.0,
            None => now.saturating_duration_since(self.since).as_secs_f32(),
        };
        self.at + c.border_light.speed * run
    }

    /// Every light's stretch of `track` at `now`: the lights evenly
    /// apart, each with its tail behind it.
    fn stretches(&self, track: &Track, c: &Config, now: Instant) -> Vec<Stretch> {
        let l = c.border_light;
        let (whole, count) = (track.length(), l.lights());
        if self.why.is_some() || whole <= 0.0 {
            return Vec::new();
        }
        let first = self.head(c, now);
        (0..count)
            .flat_map(|i| {
                let head = first + whole * i as f32 / count as f32;
                // The points go round as a clock's hand does.
                let head = if l.clockwise { head } else { whole - head };
                track.behind(head, l.length, l.clockwise)
            })
            .collect()
    }

    /// Its stretches at `now` along the outline round the cards on its
    /// monitor `m`'s popup, whose whole shapes are `lines`: walked again
    /// while a card `moves` or the cards, by their ids, are others.
    pub(super) fn round(
        &mut self,
        m: &Monitor,
        lines: &[Box<dyn Shape>],
        cards: Vec<u64>,
        moves: bool,
        now: Instant,
    ) -> Vec<Stretch> {
        if self.why.is_some() {
            return Vec::new();
        }
        let kept = (self.round.as_ref()).is_some_and(|(ids, _)| !moves && *ids == cards);
        if !kept {
            let track = laid(m).and_then(|(own, from)| {
                let shapes: Vec<&dyn Shape> =
                    (own.iter().chain(lines)).map(|s| s.as_ref()).collect();
                Track::walk(&shapes, from, m.config.border, m.size())
            });
            self.round = Some((cards, track));
        }
        let Some((_, Some(track))) = &self.round else {
            return Vec::new();
        };
        self.length = track.length();
        self.stretches(track, &m.config, now)
    }
}

/// The shapes monitor `m`'s outline is walked round without its cards,
/// and a place beside it to start from: the frame with the bar joined into
/// it, from its side away from the bar, where no card that hangs from the
/// bar moves the start; or without a frame, the bar's own box, from its
/// far side.
pub(super) fn laid(m: &Monitor) -> Option<(Vec<Box<dyn Shape>>, Point)> {
    let size = m.size();
    let bar = m.screen.bar();
    let side = bar.map_or(engine::Side::Below, |p| p.side());
    // A pixel into the monitor from the middle of `rect`'s side away from
    // the bar's edge.
    let away = |[p0, p1]: [Point; 2], inside: f32| {
        let (x, y) = ((p0.x + p1.x) / 2.0, (p0.y + p1.y) / 2.0);
        match side {
            engine::Side::Below => Point::new(x, p1.y - inside),
            engine::Side::Above => Point::new(x, p0.y + inside),
            engine::Side::Right => Point::new(p1.x - inside, y),
            engine::Side::Left => Point::new(p0.x + inside, y),
        }
    };
    if let Some(l) = m.screen.layout(size) {
        let whole = Rim {
            inset: 0.0,
            stroke: 0.0,
            soft: 0.0,
            clip: l.rim.outer,
            ..l.rim
        };
        return Some((vec![Box::new(whole)], away(l.rim.inner, 1.0)));
    }
    let p = bar?;
    let body = hang::grown(p.fill_on(size), side, p.touches(), p.edges.border);
    let shapes = hang::outline(body, side, p.hangs(), p.edges.outside(), 0.0);
    Some((shapes, away(body, -1.0)))
}

/// `stretches`, which are on the monitor, as lights on a surface `size`
/// large whose corner lies at `origin` there, with the settings `c`, in
/// `t`. Only what falls on the surface and the room round it is made.
pub(super) fn paint(
    scene: &mut Scene,
    stretches: &[Stretch],
    origin: Point,
    size: (f32, f32),
    scale: f32,
    c: &Config,
    t: &Theme,
) {
    let l = c.border_light;
    let width = l.stroke(c.border);
    let color: Rgba = l.color.resolve(t, t.on_surface);
    let room = c.line_reach() as f32;
    let within = [
        Point::new(-room, -room),
        Point::new(size.0 + room, size.1 + room),
    ];
    let reach = width / 2.0 + l.glow;
    for s in stretches {
        let points: Vec<Point> = (s.points.iter())
            .map(|p| Point::new(p.x - origin.x, p.y - origin.y))
            .collect();
        let on = (points.iter()).any(|p| meets(*p, reach, within));
        if on {
            let streak = Streak::new(&points, s.left, width, l.glow, within, scale, color);
            scene.push(streak);
        }
    }
}

/// Whether anything within `reach` of `p` falls in `rect`.
fn meets(p: Point, reach: f32, [p0, p1]: [Point; 2]) -> bool {
    p.x >= p0.x - reach && p.x <= p1.x + reach && p.y >= p0.y - reach && p.y <= p1.y + reach
}

/// Why the lights on monitor `m` stand still, with a window in
/// `fullscreen` on it or not: in the game mode, under that window, or on
/// battery, unless the settings run them there.
fn held(m: &Monitor, fullscreen: bool) -> Option<Why> {
    if crate::gamemode::on() {
        Some(Why::Gamemode)
    } else if fullscreen {
        Some(Why::Fullscreen)
    } else if !m.config.border_light.on_battery && crate::widgets::battery::on_battery() {
        Some(Why::Battery)
    } else {
        None
    }
}

/// Whether monitor `m`'s settings run any light: with a count, round a
/// line.
fn lit(m: &Monitor) -> bool {
    m.config.border_light.lights() > 0 && m.config.border > 0.0
}

impl Shell {
    /// Whether UPower is to be followed for the lights: where a monitor
    /// runs them, and stands them still on battery.
    pub(super) fn light_reads_battery(&self) -> bool {
        (self.monitors.values()).any(|m| lit(m) && !m.config.border_light.on_battery)
    }

    /// Whether the popup of monitor `output` draws its lights: once it has
    /// shown a frame with them, for as long as it has cards. Until then the
    /// surfaces under it keep theirs, so that no frame shows none.
    fn light_on_popup(&self, output: OutputId) -> bool {
        self.light_popups.contains(&output) && self.cards_on(output).next().is_some()
    }

    /// Asked with every [`App::to_redraw`](engine::App::to_redraw): starts
    /// and stops each monitor's lights as its settings and what holds them
    /// say, walks an outline that changed, and asks for the surfaces a light
    /// has come onto or left, which [`App::animating`] then keeps drawn for
    /// as long as it is over them.
    ///
    /// [`App::animating`]: engine::App::animating
    pub(super) fn step_light(&mut self) {
        let now = Instant::now();
        self.lights
            .retain(|id, _| self.monitors.get(id).is_some_and(lit));
        let cards: Vec<OutputId> = (self.light_popups.iter().copied())
            .filter(|&o| self.cards_on(o).next().is_some())
            .collect();
        self.light_popups = cards;
        let mut over: Vec<On> = Vec::new();
        let mut fps: Option<f32> = None;
        for (&id, m) in self.monitors.iter().filter(|(_, m)| lit(m)) {
            let light = (self.lights.entry(id)).or_insert_with(|| Light::new(now));
            let why = held(m, self.fullscreen.contains(&id));
            if why != light.why {
                // Where they are, so that they go on from there.
                light.at = light.head(&m.config, now);
                light.since = now;
                light.why = why;
                match why {
                    Some(why) => debug!(?why, "border light paused"),
                    None => debug!("border light running"),
                }
            }
            if why.is_some() {
                continue;
            }
            fps = Some(fps.map_or(m.config.border_light.fps, |f| {
                f.max(m.config.border_light.fps)
            }));
            let bar = m.screen.bar().map(|p| (p.rect(m.size()), p.edges));
            let laid_from: Laid = (m.size(), m.screen.frame, bar);
            if (light.fixed.as_ref()).is_none_or(|(from, _)| *from != laid_from) {
                let track = laid(m).and_then(|(own, from)| {
                    let shapes: Vec<&dyn Shape> = own.iter().map(|s| s.as_ref()).collect();
                    Track::walk(&shapes, from, m.config.border, m.size())
                });
                light.fixed = Some((laid_from, track));
                // The outline round the cards is walked from the same
                // shapes, and a card at rest would keep the old one.
                light.round = None;
            }
            let popup = self.light_popups.contains(&id);
            if popup {
                over.push(On::Popup(id));
            } else {
                light.round = None;
            }
            let Some((_, Some(track))) = &light.fixed else {
                continue;
            };
            if !popup {
                light.length = track.length();
            }
            // Kept short of the track's length, and from a recent instant,
            // so that a float holds it to a fraction of a pixel.
            if light.length > 0.0 {
                light.at = light.head(&m.config, now).rem_euclid(light.length);
                light.since = now;
            }
            if popup {
                continue;
            }
            // A frame ahead of where the lights are, so that the surface a
            // head comes onto has drawn it by then.
            let l = m.config.border_light;
            let reach = l.stroke(m.config.border) / 2.0 + l.glow + l.speed / l.fps;
            let stretches = light.stretches(track, &m.config, now);
            let size = m.size();
            for (i, piece) in m.screen.pieces(size).iter().enumerate() {
                let rect = match piece {
                    Piece::Tile(tile) => tile.landed(m.config.scale),
                    Piece::Panel(p) => m.shows(p),
                    Piece::Room(..) | Piece::Corner(..) => continue,
                };
                let on = (stretches.iter().flat_map(|s| &s.points)).any(|p| meets(*p, reach, rect));
                if on {
                    over.push(On::Surface(id, engine::SurfaceId(i)));
                }
            }
        }
        let changed: Vec<On> = (over.iter().filter(|on| !self.light_over.contains(on)))
            .chain(self.light_over.iter().filter(|on| !over.contains(on)))
            .copied()
            .collect();
        self.light_over = over;
        for on in changed {
            self.redraw_also(on);
        }
        // The engine asks again a frame of the lights' on, for the surface
        // the next head comes onto, which gets no frames until it is drawn.
        self.light_due = match (fps, self.light_due) {
            (None, _) => None,
            (Some(_), Some(due)) if due > now => Some(due),
            (Some(fps), _) => Some(now + Duration::from_secs_f32(1.0 / fps)),
        };
    }

    /// When the lights are next stepped, while any run.
    pub(super) fn light_due(&self) -> Option<Instant> {
        self.light_due
    }

    /// Whether a light is over `on`, which is drawn again for it.
    pub(super) fn light_moves(&self, on: On) -> bool {
        self.light_over.contains(&on)
    }

    /// The most frames a second the lights of the monitor `on` is on are
    /// drawn at.
    pub(super) fn light_fps(&self, on: On) -> Option<f32> {
        let (On::Surface(output, _) | On::Popup(output)) = on else {
            return None;
        };
        self.monitors
            .get(&output)
            .map(|m| m.config.border_light.fps)
    }

    /// The lights over the surface `on` of monitor `m`, whose corner lies at
    /// `origin` on the monitor, where the frame drawn has them. None while
    /// the monitor's popup draws them.
    pub(super) fn draw_light(&self, m: &Monitor, on: On, origin: Point, paint: &mut Paint) {
        let id = m.output.id;
        if !self.light_over.contains(&on) || self.light_on_popup(id) {
            return;
        }
        let Some(light) = self.lights.get(&id) else {
            return;
        };
        let Some((_, Some(track))) = &light.fixed else {
            return;
        };
        let stretches = light.stretches(track, &m.config, paint.time);
        let (c, t) = (&m.config, &self.theme);
        self::paint(
            paint.scene,
            &stretches,
            origin,
            paint.size,
            paint.scale,
            c,
            t,
        );
    }

    /// The popup of monitor `output` has shown a frame, with its lights
    /// if it has any: the surfaces under it leave theirs out from here on.
    pub(super) fn light_drew(&mut self, output: OutputId) {
        if self.lights.get(&output).is_some_and(|l| l.why.is_none())
            && self.cards_on(output).next().is_some()
            && !self.light_popups.contains(&output)
        {
            self.light_popups.push(output);
        }
    }
}

#[cfg(test)]
mod tests {
    use engine::App;

    use super::*;
    use crate::testing::output;

    /// Round a frame 8 wide with the bar joined into it, the outline is one
    /// closed line with no gap in it, so that a light goes from the frame's
    /// side onto the bar's without a jump. Its points are 2 apart, and less
    /// than 4 where the walk comes round to its start.
    #[test]
    fn the_light_crosses_from_the_frame_to_the_bar_at_one_place() {
        let mut shell = Shell::new("return { border = 2, frame = { width = 8 } }".into());
        shell.surfaces(&output(1, "DP-1"));
        let m = &shell.monitors[&OutputId(1)];
        let (own, from) = laid(m).expect("a frame");
        let shapes: Vec<&dyn Shape> = own.iter().map(|s| s.as_ref()).collect();
        let track = Track::walk(&shapes, from, m.config.border, m.size()).expect("an outline");
        assert!(track.closed());
        let whole = track.length();
        let stretches = track.behind(whole - 0.01, whole, true);
        assert_eq!(stretches.len(), 1);
        let points = &stretches[0].points;
        for pair in points.windows(2) {
            let gap = (pair[1].x - pair[0].x).hypot(pair[1].y - pair[0].y);
            assert!(gap < 4.0, "{gap} from {:?} to {:?}", pair[0], pair[1]);
        }
        let most = |f: fn(&Point) -> f32| points.iter().map(f).fold(f32::MIN, f32::max);
        let least = |f: fn(&Point) -> f32| points.iter().map(f).fold(f32::MAX, f32::min);
        assert!(least(|p| p.x) < 20.0 && most(|p| p.x) > 1900.0);
        assert!(least(|p| p.y) < 80.0 && most(|p| p.y) > 1060.0);
    }
}
