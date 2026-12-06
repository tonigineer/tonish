//! The line along a notification's lower edge on the column: what is left
//! of its time, draining as it goes, or for a critical one, which stays
//! until it is closed, the scheme's bad colour, full and still, as an
//! underlined hover draws its line. It takes one of the looks of
//! [`TimeLeft`], in the colour, strength and thickness the settings
//! give.

use renderer::{Circle, Liquid, Point, Rgba, RoundedRect, Scene, Shape, Window};

use super::TRACK;
use super::column::BOTTOM;
use crate::config::{Drains, NotificationsTimeLeft, TimeLeft};
use crate::liquid::Edge;
use crate::liquid::badge::Badge;
use crate::widgets::sheet::{SHADOW_ROUNDS, clip, draw_meter_span};
use crate::widgets::{Pen, grown};

/// Each look's thickness at a `thickness` of 1, Line's for a critical one
/// too.
const LINE: (f32, f32) = (1.5, 2.0);
const PILL: f32 = 3.0;
const EDGE: f32 = 3.0;
const SOFT: f32 = 2.0;
const GLOW: f32 = 2.0;
const RIM: f32 = 2.5;
/// At the shipped text size, how far above the edge Pill's lower side and
/// Glow's lie. Glow's halo stays inside the card but for its outermost
/// round, which reaches past the edge, where the section's window cuts it
/// off.
const PILL_ABOVE: f32 = 7.0;
const GLOW_ABOVE: f32 = 6.0;
/// At the shipped text size, how far Soft's moving end fades out and its
/// fixed one in, and Rim's moving end.
const SOFT_FADES: (f32, f32) = (32.0, 8.0);
const RIM_FADES: f32 = 24.0;
/// How much stronger Glow's line is than the setting, and how much
/// stronger its halo, at most 1.5 times, so that the halo's outer rounds
/// stay faint.
const GLOW_LINE: f32 = 0.35;
const GLOW_HALO: (f32, f32) = (2.2, 1.5);
/// The share of its time left from which a line that warns turns to the
/// alert, all the way at none.
const WARN: f32 = 0.3;

/// Where a section's line runs.
pub(super) struct Place {
    /// The section's box on the column's surface, its whole height, out to
    /// the column's sides; where its lower edge is the card's, down to the
    /// card's, which lies lower while it bounces out past its height.
    pub rect: [Point; 2],
    /// Across it, where its text starts and ends, which the looks other
    /// than Edge and Rim keep to.
    pub inset: (f32, f32),
    /// What of the section shows, as it comes out or closes up.
    pub window: [Point; 2],
    /// The bar's text size, which the column grows with.
    pub em: f32,
    pub bottom: Bottom,
}

impl Place {
    fn g(&self, v: f32) -> f32 {
        grown(self.em, v)
    }
}

/// What lies under a section's lower edge, which Edge and Rim keep to.
#[derive(Clone, Copy, Debug)]
pub(super) enum Bottom {
    /// The card's own edge, free of the bar: its fill, and how its corners
    /// there end.
    Free(Card),
    /// Another section, the "+N more" pill, or the bar.
    Inner,
}

/// The card where a section's lower edge is its own.
#[derive(Clone, Copy, Debug)]
pub(super) struct Card {
    pub fill: Fill,
    /// Its corners at the left and the right end of the edge.
    pub corners: [Corner; 2],
}

/// How the card ends at a corner of its lower edge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Corner {
    /// Rounded, as round as its fill is there.
    Round(f32),
    /// Curving out into the bar beside it, with this radius, as a column
    /// down a side bar does at its end.
    Into(f32),
}

/// The card's fill, as the column draws it.
#[derive(Clone, Copy, Debug)]
pub(super) enum Fill {
    /// Hanging from the bar's `edge`, melted into it: the badge, how far
    /// in its fill lies, inside the card's line, and from where across the
    /// edge it shows, as [`Badge::liquid`] takes them.
    Badge {
        badge: Badge,
        edge: Edge,
        inset: f32,
        cover: f32,
    },
    /// Free of the bar, under a card: a box with its line all round.
    Box { rect: [Point; 2], radii: [f32; 4] },
}

impl Fill {
    /// How round its corners are, in the order of
    /// [`RoundedRect::radii`].
    pub fn radii(&self) -> [f32; 4] {
        match *self {
            Fill::Badge {
                badge,
                edge,
                inset,
                cover,
            } => {
                badge
                    .liquid(&edge, inset, cover, Rgba::from_hex(0, 0.0))
                    .radii
            }
            Fill::Box { radii, .. } => radii,
        }
    }

    /// The fill grown `by`, in `color`, or with `outline`, its outline that
    /// wide alone, centred on its edge.
    fn push(&self, scene: &mut Scene, by: f32, outline: Option<f32>, color: Rgba) {
        match *self {
            Fill::Badge {
                badge,
                edge,
                inset,
                cover,
            } => {
                let shape = badge.liquid(&edge, inset - by, cover, color);
                match outline {
                    // Its bounds cut it, and its outline would follow the
                    // cut too: well past the outline, the cut lies outside
                    // what Rim's window shows.
                    Some(w) => scene.push(
                        Liquid {
                            bounds: crate::hang::grown(shape.bounds, edge.side, false, 2.0 * w),
                            ..shape
                        }
                        .outline(w, color),
                    ),
                    None => scene.push(shape),
                }
            }
            Fill::Box { rect, radii } => {
                let shape = RoundedRect {
                    p0: Point::new(rect[0].x - by, rect[0].y - by),
                    p1: Point::new(rect[1].x + by, rect[1].y + by),
                    radii: radii.map(|r| r + by),
                    color,
                };
                match outline {
                    Some(w) => scene.push(shape.outline(w, color)),
                    None => scene.push(shape),
                }
            }
        }
    }
}

/// How far past the card's fill the line can reach, which the column's
/// surface needs room for: Rim lies outside the fill.
pub(super) fn outside(look: &NotificationsTimeLeft) -> f32 {
    if look.look == TimeLeft::Rim {
        RIM * look.thickness
    } else {
        0.0
    }
}

/// The line of a section at `place`, `share` of whose time is left, `None`
/// for a critical one, faded as the section is, by `fade`.
pub(super) fn draw(
    scene: &mut Scene,
    pen: &Pen,
    look: &NotificationsTimeLeft,
    place: &Place,
    share: Option<f32>,
    fade: f32,
) {
    let t = pen.theme;
    let track = t.on_surface.alpha(TRACK * fade);
    let line = match share {
        None => Line {
            share: 1.0,
            drains: None,
            color: t.bad,
            strength: 1.0,
            track: None,
        },
        Some(share) if look.show => {
            let mut color = look.color.resolve(t, t.primary);
            if look.warn {
                let alert = Rgba {
                    a: color.a,
                    ..t.alert
                };
                color = color.mix(alert, (WARN - share) / WARN);
            }
            Line {
                share,
                drains: Some(look.drains),
                color,
                strength: look.strength / 100.0,
                track: look.track.then_some(track),
            }
        }
        Some(_) => return,
    };
    let at = At {
        place,
        k: look.thickness,
        fade,
        scale: pen.scale,
        track,
    };
    let window = match (&place.bottom, look.look) {
        // Edge's band ends where the card's own edge does, and Rim lies
        // outside the card, where the section's window would hide it.
        (Bottom::Free(card), TimeLeft::Edge | TimeLeft::Rim) => {
            let [p0, p1] = place.window;
            let reach = RIM * at.k + card.below() + 1.0;
            [
                Point::new(p0.x - reach, p0.y),
                Point::new(p1.x + reach, p1.y + reach),
            ]
        }
        _ => place.window,
    };
    let before = scene.set_window(Some(Window::new(window)));
    match (look.look, &place.bottom) {
        (TimeLeft::Line, _) => at.line(scene, &line, share.is_none()),
        (TimeLeft::Pill, _) => at.pill(scene, &line),
        (TimeLeft::Soft, _) => at.soft(scene, &line),
        (TimeLeft::Glow, _) => at.glow(scene, &line),
        (TimeLeft::Rim, Bottom::Free(card)) => at.rim(scene, &line, card),
        (TimeLeft::Edge, bottom) | (TimeLeft::Rim, bottom @ Bottom::Inner) => {
            at.edge(scene, &line, bottom)
        }
    }
    scene.set_window(before);
}

impl Corner {
    /// How far in from the edge's end its curve starts: none at a concave
    /// one, whose curve lies below the edge.
    fn round(self) -> f32 {
        match self {
            Corner::Round(r) => r,
            Corner::Into(_) => 0.0,
        }
    }
}

impl Card {
    /// How far below its lower edge the card's fill reaches, as its concave
    /// corners curve out into the bar.
    fn below(&self) -> f32 {
        (self.corners.iter())
            .map(|c| match *c {
                Corner::Into(r) => r,
                Corner::Round(_) => 0.0,
            })
            .fold(0.0, f32::max)
    }
}

/// What a look draws: how much of its span, which way it drains, `None`
/// for one that stays full and still, its colour and strength, from 0 to
/// 1, and its track's colour, where it has one.
struct Line {
    share: f32,
    drains: Option<Drains>,
    color: Rgba,
    strength: f32,
    track: Option<Rgba>,
}

impl Line {
    /// Its stretch of the span from `a` to `b`.
    fn span(&self, (a, b): (f32, f32)) -> (f32, f32) {
        let len = (b - a) * self.share;
        match self.drains {
            None | Some(Drains::Start) => (a, a + len),
            Some(Drains::End) => (b - len, b),
            Some(Drains::Middle) => {
                let middle = (a + b) / 2.0;
                (middle - len / 2.0, middle + len / 2.0)
            }
        }
    }

    /// Whether its left end moves as its time goes, and its right one.
    fn moving(&self) -> [bool; 2] {
        match self.drains {
            None => [false, false],
            Some(Drains::Start) => [false, true],
            Some(Drains::End) => [true, false],
            Some(Drains::Middle) => [true, true],
        }
    }

    /// Its colour as strong as `strength` times its own, as far as `fade`
    /// has brought the section in.
    fn ink(&self, strength: f32, fade: f32) -> Rgba {
        self.color.faded(strength.min(1.0) * fade)
    }
}

/// Where and how a section's line is drawn: its place, the settings'
/// thickness, the section's fade, the surface's scale, and the track's
/// colour.
struct At<'a> {
    place: &'a Place,
    k: f32,
    fade: f32,
    scale: f32,
    track: Rgba,
}

impl At<'_> {
    fn bottom(&self) -> f32 {
        self.place.rect[1].y
    }

    /// `x` on the nearest physical pixel's edge, where two of Edge's
    /// shapes meet, so that a translucent colour, which both would
    /// antialias there, shows no seam.
    fn snap(&self, x: f32) -> f32 {
        (x * self.scale).round() / self.scale
    }

    /// Thin, on the edge, in from the sides.
    fn line(&self, scene: &mut Scene, line: &Line, critical: bool) {
        let th = if critical { LINE.1 } else { LINE.0 } * self.k;
        let (x0, x1) = self.place.inset;
        let d = self.bottom();
        let bar = |(u0, u1): (f32, f32), color| RoundedRect {
            p0: Point::new(u0, d - th),
            p1: Point::new(u1, d),
            radii: [th / 2.0; 4],
            color,
        };
        if let Some(track) = line.track {
            scene.push(bar((x0, x1), track));
        }
        if line.share > 0.0 {
            let color = line.ink(line.strength, self.fade);
            scene.push(bar(line.span((x0, x1)), color));
        }
    }

    /// A meter lifted off the edge, on its track, as a notification's
    /// progress draws. Thick, it comes down toward the edge rather than up
    /// over the section's last row.
    fn pill(&self, scene: &mut Scene, line: &Line) {
        let th = PILL * self.k;
        let (x0, x1) = self.place.inset;
        let g = |v| self.place.g(v);
        let y1 = self.bottom() - g(PILL_ABOVE).min(g(BOTTOM) - th).max(0.0);
        let room = [Point::new(x0, y1 - th), Point::new(x1, y1)];
        let span = (line.share > 0.0).then(|| line.span((0.0, 1.0)));
        let color = line.ink(line.strength, self.fade);
        draw_meter_span(scene, room, span, self.track, color);
    }

    /// As Line, a little thicker, its moving ends fading out and its fixed
    /// ones in, so that neither end is a cut.
    fn soft(&self, scene: &mut Scene, line: &Line) {
        let th = SOFT * self.k;
        let (x0, x1) = self.place.inset;
        let d = self.bottom();
        let bar = |(u0, u1): (f32, f32), color| RoundedRect {
            p0: Point::new(u0, d - th),
            p1: Point::new(u1, d),
            radii: [th / 2.0; 4],
            color,
        };
        if let Some(track) = line.track {
            scene.push(bar((x0, x1), track));
        }
        let (u0, u1) = line.span((x0, x1));
        if u1 <= u0 {
            return;
        }
        let g = |v| self.place.g(v);
        let [fa, fb] = line
            .moving()
            .map(|m| g(if m { SOFT_FADES.0 } else { SOFT_FADES.1 }));
        // Shorter than its fades, it fades over most of its length rather
        // than never reaching its colour.
        let fit = (0.9 * (u1 - u0) / (fa + fb)).min(1.0);
        let rect = [Point::new(u0, d - th - 1.0), Point::new(u1, d + 1.0)];
        let before = clip(scene, rect, [fa * fit, 0.0, fb * fit, 0.0]);
        scene.push(bar((u0, u1), line.ink(line.strength, self.fade)));
        scene.set_window(before);
    }

    /// Thin, under a halo of its colour, as the sound's line glows: rounds
    /// grown out of it, fainter the further out, as nothing blurs here.
    fn glow(&self, scene: &mut Scene, line: &Line) {
        let th = GLOW * self.k;
        let (x0, x1) = self.place.inset;
        let y1 = self.bottom() - self.place.g(GLOW_ABOVE);
        let y0 = y1 - th;
        let bar = |(u0, u1): (f32, f32), grow: f32, color| RoundedRect {
            p0: Point::new(u0 - grow, y0 - grow),
            p1: Point::new(u1 + grow, y1 + grow),
            radii: [th / 2.0 + grow; 4],
            color,
        };
        if let Some(track) = line.track {
            scene.push(bar((x0, x1), 0.0, track));
        }
        if line.share <= 0.0 {
            return;
        }
        let span = line.span((x0, x1));
        let halo = (GLOW_HALO.0 * line.strength).min(GLOW_HALO.1);
        for (grow, a) in SHADOW_ROUNDS {
            let color = line.color.faded(a * halo * self.fade);
            scene.push(bar(span, grow, color));
        }
        let color = line.ink(line.strength + GLOW_LINE, self.fade);
        scene.push(bar(span, 0.0, color));
    }

    /// A band along the whole edge, filling the card's corner at a fixed
    /// end and rounding down onto the edge at a moving one; where the card
    /// has no corners under it, square at both sides.
    fn edge(&self, scene: &mut Scene, line: &Line, bottom: &Bottom) {
        let th = EDGE * self.k;
        let [p0, p1] = self.place.rect;
        let card = match bottom {
            Bottom::Free(card) => Some(card),
            Bottom::Inner => None,
        };
        if let Some(track) = line.track {
            self.band(scene, card, (p0.x, p1.x), [false; 2], th, track);
        }
        if line.share > 0.0 {
            let span = line.span((p0.x, p1.x));
            let color = line.ink(line.strength, self.fade);
            self.band(scene, card, span, line.moving(), th, color);
        }
    }

    /// Edge's band from `u0` to `u1`, `th` thick, its ends that are
    /// `moving` round.
    ///
    /// Its body is the card's own fill under a window of the band, so that
    /// it fills the card's corners on every hang, the side bars' included,
    /// and the GPU draws it as it draws the card. Its round end is a quarter
    /// of a circle on the edge: a rounded box could make it only half as
    /// round as it is thick. That circle can't follow the card's curve, so
    /// within reach of a corner it shrinks, to nothing where the corner
    /// starts, and past that the band ends square, cut by the corner.
    fn band(
        &self,
        scene: &mut Scene,
        card: Option<&Card>,
        (u0, u1): (f32, f32),
        [ml, mr]: [bool; 2],
        th: f32,
        color: Rgba,
    ) {
        let len = u1 - u0;
        if len <= 0.0 {
            return;
        }
        let [p0, p1] = self.place.rect;
        let d = p1.y;
        let corners = card.map_or([Corner::Into(0.0); 2], |c| c.corners);
        let (lo, hi) = (p0.x + corners[0].round(), p1.x - corners[1].round());
        let most = th.min(if ml && mr { len / 2.0 } else { len });
        let rl = if ml { most.min(u0 - lo).max(0.0) } else { 0.0 };
        let rr = if mr { most.min(hi - u1).max(0.0) } else { 0.0 };
        let cl = if rl > 0.0 { self.snap(u0 + rl) } else { u0 };
        let cr = if rr > 0.0 { self.snap(u1 - rr) } else { u1 };
        // A fixed end at a rounded corner reaches past the box, where the
        // card's own curve cuts it, rather than cutting it twice.
        let past = |c: Corner| match c {
            Corner::Round(_) if card.is_some() => 1.0,
            _ => 0.0,
        };
        let left = if ml { cl } else { cl - past(corners[0]) };
        let right = if mr { cr } else { cr + past(corners[1]) };
        if right > left {
            match card {
                Some(card) => self.body(scene, card, (left, right), th, color),
                None => scene.push(RoundedRect {
                    p0: Point::new(left, d - th),
                    p1: Point::new(right, d),
                    radii: [0.0; 4],
                    color,
                }),
            }
        }
        // Cut where the round end meets the body and along the edge, as the
        // body is; its other sides are its own.
        for (r, c, from, to) in [(rl, cl, cl - rl - 1.0, cl), (rr, cr, cr, cr + rr + 1.0)] {
            if r > 0.0 {
                let rect = [Point::new(from, d - r - 1.0), Point::new(to, d)];
                let before = clip(scene, rect, [0.0; 4]);
                scene.push(Circle {
                    center: Point::new(c, d),
                    r,
                    color,
                });
                scene.set_window(before);
            }
        }
    }

    /// Edge's body from `x0` to `x1` across a card's lower edge, `th`
    /// thick: its fill under windows of the band. Below the edge, the
    /// window reaches past the fill, which cuts the band as it cuts the
    /// card, once, as the window cuts the round ends; but a concave corner's
    /// curve runs on below the edge, and there the window cuts it.
    fn body(&self, scene: &mut Scene, card: &Card, (x0, x1): (f32, f32), th: f32, color: Rgba) {
        let [p0, p1] = self.place.rect;
        let d = p1.y;
        let (a, b) = match card.corners {
            [Corner::Into(r), _] => (self.snap(p0.x + r).clamp(x0, x1), x1),
            [_, Corner::Into(r)] => (x0, self.snap(p1.x - r).clamp(x0, x1)),
            _ => (x0, x1),
        };
        for (from, to, below) in [(x0, a, d), (a, b, d + 1.0), (b, x1, d)] {
            if to > from {
                let rect = [Point::new(from, d - th), Point::new(to, below)];
                let before = clip(scene, rect, [0.0; 4]);
                card.fill.push(scene, 0.0, None, color);
                scene.set_window(before);
            }
        }
    }

    /// The card's own outline, thick, outside its fill, round its lower
    /// corners from where they start, its moving ends fading. It is the
    /// card's fill again, outlined, for the reasons Edge's body is.
    fn rim(&self, scene: &mut Scene, line: &Line, card: &Card) {
        let w = RIM * self.k;
        let [p0, p1] = self.place.rect;
        let d = p1.y;
        let top = d - card.corners[0].round().max(card.corners[1].round());
        let below = d + w + card.below() + 1.0;
        // Out round a rounded corner; at a concave one, to the bar.
        let side = |c: Corner| match c {
            Corner::Round(_) => w,
            Corner::Into(_) => 0.0,
        };
        let (lo, hi) = (p0.x - side(card.corners[0]), p1.x + side(card.corners[1]));
        if let Some(track) = line.track {
            let rect = [Point::new(lo, top), Point::new(hi, below)];
            let before = clip(scene, rect, [0.0; 4]);
            card.fill.push(scene, w / 2.0, Some(w), track);
            scene.set_window(before);
        }
        let (u0, u1) = line.span((lo, hi));
        if u1 <= u0 {
            return;
        }
        let fade = self.place.g(RIM_FADES).min((u1 - u0) * 0.9);
        let [fa, fb] = line.moving().map(|m| if m { fade } else { 0.0 });
        let rect = [Point::new(u0, top), Point::new(u1, below)];
        let before = clip(scene, rect, [fa, 0.0, fb, 0.0]);
        let color = line.ink(line.strength, self.fade);
        card.fill.push(scene, w / 2.0, Some(w), color);
        scene.set_window(before);
    }
}

#[cfg(test)]
mod tests {
    use renderer::snapshot::Picture;

    use super::*;
    use crate::config::{Config, Paint, Role};
    use crate::testing::{self, with_pen};
    use crate::theme::Theme;

    const LOOKS: [TimeLeft; 6] = [
        TimeLeft::Line,
        TimeLeft::Pill,
        TimeLeft::Edge,
        TimeLeft::Soft,
        TimeLeft::Glow,
        TimeLeft::Rim,
    ];
    const GREEN: u32 = 0x20c060;

    /// A section 300 wide and 80 deep at (10, 10), its text 14 in from its
    /// sides, at the shipped text size, with `bottom` under it.
    fn place(bottom: Bottom) -> Place {
        let rect = [Point::new(10.0, 10.0), Point::new(310.0, 90.0)];
        Place {
            rect,
            inset: (24.0, 296.0),
            window: rect,
            em: crate::fonts::SHIPPED,
            bottom,
        }
    }

    /// The card under [`place`] where its lower edge is the card's: a box
    /// rounded 10 at every corner.
    fn card() -> Bottom {
        let [p0, p1] = place(Bottom::Inner).rect;
        Bottom::Free(Card {
            fill: Fill::Box {
                rect: [p0, p1],
                radii: [10.0; 4],
            },
            corners: [Corner::Round(10.0); 2],
        })
    }

    /// Where `look` draws in these tests, and the span it drains along:
    /// Rim round a card's corners, which it needs, the others above
    /// another section.
    fn case(look: TimeLeft) -> (Place, (f32, f32)) {
        match look {
            TimeLeft::Rim => (place(card()), (10.0 - RIM, 310.0 + RIM)),
            TimeLeft::Edge => (place(Bottom::Inner), (10.0, 310.0)),
            _ => (place(Bottom::Inner), (24.0, 296.0)),
        }
    }

    /// The shipped line in `look`, opaque green at full strength, with
    /// `change` made.
    fn solid(
        look: TimeLeft,
        change: impl FnOnce(&mut NotificationsTimeLeft),
    ) -> NotificationsTimeLeft {
        let mut line = NotificationsTimeLeft {
            look,
            color: Paint::Own(Rgba::from_hex(GREEN, 1.0)),
            strength: 100.0,
            ..Config::default().notifications.time_left
        };
        change(&mut line);
        line
    }

    /// What `look` pushes at `place` with `share` of its time left, the
    /// section `fade` of the way in.
    fn drawn(look: &NotificationsTimeLeft, place: &Place, share: Option<f32>, fade: f32) -> Scene {
        with_pen(|pen| {
            let mut scene = Scene::new();
            draw(&mut scene, pen, look, place, share, fade);
            scene
        })
    }

    /// What the CPU draws of [`drawn`] at full fade, 320 × 100.
    fn painted(look: &NotificationsTimeLeft, place: &Place, share: Option<f32>) -> Picture {
        let scene = drawn(look, place, share, 1.0);
        Picture::paint((320.0, 100.0), 1.0, &scene.shapes)
    }

    /// The most opaque pixel of the column `x` across, premultiplied, the
    /// first of them from the top.
    fn strongest(p: &Picture, x: f32) -> [u8; 4] {
        (0..p.h as usize)
            .map(|y| testing::at(&p.px, p.w as usize, (x as usize, y)))
            .fold([0; 4], |best, px| if px[3] > best[3] { px } else { best })
    }

    /// Half its time left, half its span shows in every look: the half at
    /// its start, the one at its end, or the one round its middle.
    #[test]
    fn the_line_drains_to_the_share_left_from_its_start_middle_or_end() {
        for look in LOOKS {
            let (place, (a, b)) = case(look);
            let along = |share: f32| a + (b - a) * share;
            for (drains, lit, clear) in [
                (Drains::Start, &[0.25][..], &[0.75][..]),
                (Drains::End, &[0.75], &[0.25]),
                (Drains::Middle, &[0.5], &[0.15, 0.85]),
            ] {
                let p = painted(&solid(look, |l| l.drains = drains), &place, Some(0.5));
                for &share in lit {
                    let alpha = strongest(&p, along(share))[3];
                    assert!(alpha >= 128, "{look:?}, {drains:?}, at {share}: {alpha}");
                }
                // Nothing there, or Pill's faint track.
                let gone = if look == TimeLeft::Pill { 32 } else { 0 };
                for &share in clear {
                    let alpha = strongest(&p, along(share))[3];
                    assert!(alpha <= gone, "{look:?}, {drains:?}, at {share}: {alpha}");
                }
            }
        }
        // Thin, it ends where its share does.
        let (place, (a, b)) = case(TimeLeft::Line);
        let p = painted(&solid(TimeLeft::Line, |_| ()), &place, Some(0.4));
        let lit: Vec<usize> = (0..p.w as usize)
            .filter(|&x| strongest(&p, x as f32)[3] > 0)
            .collect();
        let (first, last) = (lit[0] as f32, lit[lit.len() - 1] as f32 + 1.0);
        assert!((first - a).abs() <= 1.0, "{first}");
        assert!((last - (a + (b - a) * 0.4)).abs() <= 1.0, "{last}");
    }

    /// Its own colour until 30 % of its time is left, the alert's at none,
    /// and half way between at 15 %; without `warn`, its own to the end.
    #[test]
    fn warns_at_the_end_turns_to_the_alert_over_the_last_30_percent() {
        let t = Theme::builtin();
        let green = Rgba::from_hex(GREEN, 1.0);
        let color = |warn: bool, share: f32| {
            let line = solid(TimeLeft::Line, |l| l.warn = warn);
            let scene = drawn(&line, &place(Bottom::Inner), Some(share), 1.0);
            assert_eq!(scene.shapes.len(), 1);
            scene.shapes[0].color()
        };
        assert_eq!(color(true, 0.6), green);
        assert_eq!(color(true, 0.3), green);
        assert_eq!(color(true, 0.15), green.mix(t.alert, 0.5));
        let end = color(true, 0.001);
        let near = |a: u8, b: u8| a.abs_diff(b) <= 2;
        assert!(near(end.r, t.alert.r) && near(end.g, t.alert.g) && near(end.b, t.alert.b));
        assert_eq!(color(false, 0.15), green);
    }

    /// Out to both ends of its span, in the scheme's bad colour at full
    /// strength, whatever the settings say of its colour, strength, drain
    /// and warning, and while `show` is off too.
    #[test]
    fn a_critical_one_is_full_still_and_bad_in_each_look() {
        let bad = Theme::builtin().bad;
        for look in LOOKS {
            let (place, (a, b)) = case(look);
            let line = solid(look, |l| {
                (l.show, l.strength, l.drains, l.warn) = (false, 10.0, Drains::Middle, true);
            });
            let p = painted(&line, &place, None);
            for x in [a + 10.0, (a + b) / 2.0, b - 10.0] {
                assert_eq!(
                    strongest(&p, x),
                    [bad.r, bad.g, bad.b, 255],
                    "{look:?}, at {x}"
                );
            }
        }
    }

    /// Faint, out to the end of the span past where the line has drained
    /// from, and under the line, which covers it; Pill always has it.
    #[test]
    fn the_track_lies_under_the_whole_span() {
        for look in LOOKS {
            let (place, (a, b)) = case(look);
            let at = |track: bool| {
                let p = painted(&solid(look, |l| l.track = track), &place, Some(0.25));
                let along = |share: f32| strongest(&p, a + (b - a) * share);
                (along(0.1), along(0.9))
            };
            let (under, past) = at(true);
            assert_eq!(under, [0x20, 0xc0, 0x60, 255], "{look:?}");
            assert!(past[3] > 0 && past[3] <= 32, "{look:?}: {past:?}");
            let (_, without) = at(false);
            if look == TimeLeft::Pill {
                assert_eq!(without, past, "Pill's meter");
            } else {
                assert_eq!(without[3], 0, "{look:?}");
            }
        }
    }

    /// `color` resolved in the theme, the scheme's being its accent, at
    /// `strength` per cent, times the section's fade.
    #[test]
    fn the_colour_and_strength_are_the_settings() {
        let t = Theme::builtin();
        let color = |paint: Paint, strength: f32, fade: f32| {
            let line = solid(TimeLeft::Line, |l| {
                (l.color, l.strength) = (paint, strength)
            });
            let scene = drawn(&line, &place(Bottom::Inner), Some(0.5), fade);
            scene.shapes[0].color()
        };
        assert_eq!(
            color(Paint::Scheme, 45.0, 1.0),
            t.primary.alpha(0.45),
            "as the line was before it had settings"
        );
        assert_eq!(color(Paint::Role(Role::Good), 100.0, 1.0), t.good);
        let own = Rgba::from_hex(0xff3366, 1.0);
        assert_eq!(color(Paint::Own(own), 80.0, 1.0), own.alpha(0.8));
        assert_eq!(color(Paint::Own(own), 80.0, 0.5), own.alpha(0.4));
    }

    /// As thick as `thickness` times the look's own.
    #[test]
    fn the_thickness_scales_each_look_s_own() {
        for (look, own) in [
            (TimeLeft::Line, LINE.0),
            (TimeLeft::Pill, PILL),
            (TimeLeft::Edge, EDGE),
            (TimeLeft::Soft, SOFT),
            (TimeLeft::Glow, GLOW),
        ] {
            for k in [0.5, 1.0, 3.0] {
                let line = solid(look, |l| l.thickness = k);
                let scene = drawn(&line, &place(Bottom::Inner), Some(0.5), 1.0);
                let thick = (scene.shapes.iter()).any(|s| {
                    let [p0, p1] = s.bounds();
                    (p1.y - p0.y - own * k).abs() < 0.01
                });
                assert!(thick, "{look:?} at {k}");
            }
        }
    }

    /// However thick, Pill lies between the section's last row, which ends
    /// `BOTTOM` above its edge, and the edge.
    #[test]
    fn pill_keeps_below_the_last_row() {
        let place = place(Bottom::Inner);
        let d = place.rect[1].y;
        for k in [0.5, 1.0, 2.0, 3.0] {
            let line = solid(TimeLeft::Pill, |l| l.thickness = k);
            for s in drawn(&line, &place, Some(0.5), 1.0).shapes {
                let [p0, p1] = s.bounds();
                let between = p0.y >= d - BOTTOM - 0.01 && p1.y <= d + 0.01;
                assert!(between, "at {k}: {p0:?} to {p1:?}");
            }
        }
    }
}
