//! The widget on the bar. Along the top or the bottom, its pieces side by
//! side, the rates level with the histogram's halves; down a side, one
//! under the other, the histogram as wide as the bar has room for. The ping
//! shows in the settings' style: a thin bar below the histogram, an upright
//! bar behind the rates, or a signal's bars after them.

use renderer::{Point, Rgba, RoundedRect, Scene};

use super::figures::{MIN_FULL, quality};
use super::{Net, Reading};
use crate::config::PingStyle;
use crate::fonts::Face;
use crate::panel::Orientation;
use crate::theme::Theme;
use crate::units::short;
use crate::widgets::rates::{full, level};
use crate::widgets::{Align, Fit, Pen, toward_text};

/// Along a bar on the top or the bottom: the room at either end and between
/// two pieces, and a column's step and width.
const PAD: f32 = 4.0;
const GAP: f32 = 6.0;
const STEP: f32 = 3.0;
const COLUMN: f32 = 2.0;
/// The ping's thin bar: the room above it below the histogram, how thick
/// it is, and how long it is without a histogram over it.
const BELOW_GAP: f32 = 3.0;
const BELOW_H: f32 = 2.0;
const ALONE: f32 = 34.0;
/// The ping's upright bar: its width, and the room before it on a bar down
/// a side, where it shares the rates' width.
const BESIDE_W: f32 = 2.5;
const BESIDE_GAP: f32 = 3.5;
/// A signal's bars: how many, how far apart and how wide, and how high
/// down a side, where nothing sets their height.
const BARS: usize = 4;
const BAR_STEP: f32 = 3.0;
const BAR_W: f32 = 2.0;
const BARS_W: f32 = (BARS - 1) as f32 * BAR_STEP + BAR_W;
const BARS_H: f32 = 10.0;
/// The sweep up a signal's lit bars at each answer, its figures picked by
/// eye beside other looks: its crest crosses this many bars a second,
/// lights those within this many bars of it, and at its height takes a bar
/// this far toward the text's colour. It has passed the last bar within
/// this many seconds.
const SWEEP_SPEED: f32 = 9.0;
const SWEEP_CREST: f32 = 1.2;
const SWEEP_LIGHT: f32 = 0.55;
pub(super) const SWEEP: f32 = 0.6;
/// Behind a ping that went unanswered: how opaque its red is, and how
/// opaque a signal's bars blink it first, fading to that in `BLINK`
/// seconds.
const LOST: f32 = 0.45;
const LOST_BLINK: f32 = 0.8;
const BLINK: f32 = 0.5;
/// Down a side: how wide the histogram is at most, and how high each of
/// its halves.
pub(super) const ACROSS: f32 = 36.0;
const HALF: f32 = 10.0;
/// The least a widget with nothing on is long, so that it can be found.
const LEAST: f32 = 8.0;

/// Where the pieces are along a bar on the top or the bottom, from the
/// widget's start: the histogram, a ping's bar on its own, the rates' end,
/// the ping's upright bar and a signal's bars.
#[derive(Debug, Default, PartialEq)]
pub(super) struct Along {
    pub(super) histogram: Option<f32>,
    pub(super) alone: Option<f32>,
    pub(super) rates: Option<f32>,
    pub(super) beside: Option<f32>,
    pub(super) bars: Option<f32>,
    pub(super) length: f32,
}

/// Where the pieces are down a bar along a side, from the widget's top:
/// the histogram's middle, a ping's thin bar, the middle of the rates'
/// first line and the top of a signal's bars.
#[derive(Debug, Default, PartialEq)]
pub(super) struct Down {
    pub(super) histogram: Option<f32>,
    pub(super) alone: Option<f32>,
    pub(super) rates: Option<f32>,
    pub(super) bars: Option<f32>,
    pub(super) length: f32,
}

impl Net {
    /// How far across the bar it reaches: the histogram's height, or its
    /// rates down a side.
    pub(crate) fn across(&self) -> f32 {
        match self.orientation {
            Orientation::Horizontal => (2.0 * self.half_shipped() + 1.0) * self.k,
            Orientation::Vertical => self.across,
        }
    }

    /// Scales the widget to fit across the bar and measures it along.
    pub(super) fn fit(&mut self, fit: Fit) {
        match self.orientation {
            Orientation::Horizontal => {
                let below = if self.below() {
                    BELOW_GAP + BELOW_H
                } else {
                    0.0
                };
                self.k = fit.scale(2.0 * self.half_shipped() + 1.0 + below);
                self.length = self.along().length;
            }
            Orientation::Vertical => {
                self.unit = fit.zoom;
                self.across = (ACROSS * fit.zoom).min(fit.inner());
                self.k = fit.scale(self.rate_w + self.beside_room());
                self.length = self.down().length;
            }
        }
    }

    /// Whether the ping's thin bar is under the histogram.
    fn below(&self) -> bool {
        self.style() == Some(PingStyle::Below) && self.histogram
    }

    /// Down a side, the room the ping's upright bar takes from the rates'.
    fn beside_room(&self) -> f32 {
        if self.style() == Some(PingStyle::Behind) {
            BESIDE_W + BESIDE_GAP
        } else {
            0.0
        }
    }

    /// `v` scaled to fit the bar.
    fn s(&self, v: f32) -> f32 {
        v * self.k
    }

    /// A half of the histogram along the top or the bottom, before it is
    /// scaled: a rate's line, so that each rate sits level with its half.
    fn half_shipped(&self) -> f32 {
        (self.value * 1.05).max(5.0)
    }

    fn histogram_w(&self) -> f32 {
        self.s((self.seconds + 1) as f32 * STEP + COLUMN)
    }

    /// The room for a line of rates down a side.
    fn rate_line(&self) -> f32 {
        self.s(self.value * 1.25)
    }

    pub(super) fn along(&self) -> Along {
        let mut a = Along::default();
        let (pad, gap) = (self.s(PAD), self.s(GAP));
        let mut x = pad;
        let mut next = |w: f32| {
            if x > pad {
                x += gap;
            }
            let at = x;
            x += w;
            at
        };
        if self.histogram {
            a.histogram = Some(next(self.histogram_w()));
        } else if self.style() == Some(PingStyle::Below) {
            a.alone = Some(next(self.s(ALONE)));
        }
        if self.rates {
            let w = self.s(self.rate_w);
            a.rates = Some(next(w) + w);
        }
        if self.style() == Some(PingStyle::Behind) {
            a.beside = Some(next(self.s(BESIDE_W)));
        }
        if self.style() == Some(PingStyle::Bars) {
            a.bars = Some(next(self.s(BARS_W)));
        }
        a.length = (x + pad).max(2.0 * pad + self.s(LEAST));
        a
    }

    pub(super) fn down(&self) -> Down {
        let u = self.unit;
        let mut d = Down::default();
        let mut y = PAD * u;
        if self.histogram {
            d.histogram = Some(y + (HALF + 2.0) * u);
            y += 2.0 * (HALF + 2.0) * u;
        }
        if self.style() == Some(PingStyle::Below) {
            d.alone = Some(y + 2.5 * u);
            y += 7.0 * u;
        }
        if self.rates {
            let line = self.rate_line();
            d.rates = Some(y + line / 2.0);
            y += 2.0 * line;
        }
        if self.style() == Some(PingStyle::Bars) {
            d.bars = Some(y + 2.0 * u);
            y += (BARS_H + 4.0) * u;
        }
        d.length = (y + PAD * u).max((2.0 * PAD + LEAST) * u);
        d
    }

    /// The ping's colour, from bad through so-so to good with its quality.
    fn ping_color(&self, ms: f32) -> Rgba {
        let c = self.colors.get();
        let q = quality(ms);
        (c.bad.mix(c.warn, q * 4.0)).mix(c.good, (q - 0.25) * 4.0)
    }

    /// Behind a ping's bar: red while it goes unanswered.
    fn ping_back(&self, ping: Option<Option<f32>>, ink: Rgba) -> Rgba {
        if ping == Some(None) {
            self.colors.get().bad.alpha(LOST)
        } else {
            ink.alpha(0.09)
        }
    }

    /// The ping as a thin bar from `(x, y)`, `w` by `h`, filled from the
    /// start: the fuller the better.
    fn ping_bar(&self, scene: &mut Scene, ping: Option<Option<f32>>, at: [f32; 4], ink: Rgba) {
        let [x, y, w, h] = at;
        scene.push(bar(x, y, w, h, self.ping_back(ping, ink)));
        if let Some(Some(ms)) = ping {
            let full = 0.15 + 0.85 * quality(ms);
            scene.push(bar(x, y, w * full, h, self.ping_color(ms)));
        }
    }

    /// The ping as an upright bar, filled from the bottom.
    fn ping_upright(&self, scene: &mut Scene, ping: Option<Option<f32>>, at: [f32; 4], ink: Rgba) {
        let [x, y, w, h] = at;
        scene.push(bar(x, y, w, h, self.ping_back(ping, ink)));
        if let Some(Some(ms)) = ping {
            let full = h * (0.15 + 0.85 * quality(ms));
            scene.push(bar(x, y + h - full, w, full, self.ping_color(ms)));
        }
    }

    /// The ping of `r` as a signal's bars from `(x, bottom)`, `h` high at
    /// the most, `unit` their scale: the more lit, the quicker. Each answer
    /// sweeps up the lit bars and each loss blinks the rest, since a ping
    /// as quick as the one before lights the same bars, and would not be
    /// seen to come back.
    fn ping_bars(
        &self,
        scene: &mut Scene,
        r: &Reading,
        (x, bottom): (f32, f32),
        h: f32,
        unit: f32,
        theme: &Theme,
    ) {
        let ink = theme.on_surface;
        let (lit, color) = match r.ping {
            Some(Some(ms)) => (signal(quality(ms)), self.ping_color(ms)),
            _ => (0, ink),
        };
        let unlit = if r.ping == Some(None) {
            let blink = r.answered.map_or(0.0, |s| (1.0 - s / BLINK).max(0.0));
            self.colors
                .get()
                .bad
                .alpha(LOST + (LOST_BLINK - LOST) * blink)
        } else {
            ink.alpha(0.15)
        };
        for i in 0..BARS {
            let bh = h * (i + 1) as f32 / BARS as f32;
            let c = if i < lit {
                let crest = r.answered.map_or(0.0, |s| sweep(s, i));
                toward_text(color, SWEEP_LIGHT * crest, theme)
            } else {
                unlit
            };
            let x = x + i as f32 * BAR_STEP * unit;
            scene.push(bar(x, bottom - bh, BAR_W * unit, bh, c));
        }
    }

    /// A rate ending at `x`, the middle of its digits at `y`, rather than
    /// the middle of its line, so that it sits level with its half.
    fn write_rate(
        &self,
        pen: &mut Pen,
        scene: &mut Scene,
        text: &str,
        (x, y): (f32, f32),
        color: Rgba,
    ) {
        let face = Face::Named(&self.face);
        let size = self.s(self.value);
        let lift = (pen.fonts.face(face)).map_or(0.0, |f| f.capitals(size));
        let at = Point::new(x, y - lift);
        pen.write_in(face, scene, text, at, Align::End, size, color);
    }

    /// The widget on the bar, its middle at `center`, as `r` has it.
    pub(super) fn draw_bar(&self, scene: &mut Scene, center: Point, pen: &mut Pen, r: &Reading) {
        let ink = pen.theme.on_surface;
        let colors = (self.colors.get().down, self.colors.get().up);
        // A rate below the floor, which shows no column, dims.
        let rate = |v: f32, c: Rgba| (short(v), c.faded(if v >= self.floor { 1.0 } else { 0.5 }));
        let up = rate(r.up, self.colors.get().up);
        let down = rate(r.down, self.colors.get().down);
        let full = full(&r.seconds, MIN_FULL);
        match self.orientation {
            Orientation::Horizontal => {
                let (a, k) = (self.along(), self.k);
                let start = center.x - self.length / 2.0;
                let half = self.s(self.half_shipped());
                // The ping's bar below takes room under the histogram,
                // which moves up by half of it.
                let middle = if self.below() {
                    center.y - (BELOW_GAP + BELOW_H) / 2.0 * k
                } else {
                    center.y
                };
                if let Some(x) = a.histogram {
                    let columns = Columns {
                        x: start + x,
                        step: STEP * k,
                        w: COLUMN * k,
                        middle,
                        half,
                        stub: Some(ink.alpha(0.12)),
                        unit: k,
                    };
                    columns.draw(scene, r, full, self.floor, colors, 1.0);
                    if self.below() {
                        let y = middle + half + BELOW_GAP * k;
                        let at = [
                            start + x + 3.0 * k,
                            y,
                            self.histogram_w() - 6.0 * k,
                            BELOW_H * k,
                        ];
                        self.ping_bar(scene, r.ping, at, ink);
                    }
                }
                if let Some(x) = a.alone {
                    let at = [
                        start + x,
                        center.y - BELOW_H / 2.0 * k,
                        ALONE * k,
                        BELOW_H * k,
                    ];
                    self.ping_bar(scene, r.ping, at, ink);
                }
                if let Some(end) = a.rates {
                    let x = start + end;
                    let offset = 0.5 * k + half / 2.0;
                    self.write_rate(pen, scene, &up.0, (x, middle - offset), up.1);
                    self.write_rate(pen, scene, &down.0, (x, middle + offset), down.1);
                }
                let (top, h) = (middle - half - 0.5 * k, 2.0 * half + k);
                if let Some(x) = a.beside {
                    self.ping_upright(scene, r.ping, [start + x, top, BESIDE_W * k, h], ink);
                }
                if let Some(x) = a.bars {
                    self.ping_bars(scene, r, (start + x, top + h), h, k, pen.theme);
                }
            }
            Orientation::Vertical => {
                let d = self.down();
                let (u, k, across) = (self.unit, self.k, self.across);
                let left = center.x - across / 2.0;
                let top = center.y - self.length / 2.0;
                if let Some(y) = d.histogram {
                    // As many columns as the seconds, in the width there is.
                    let step = across / (self.seconds as f32 + 1.0 + 0.66);
                    let columns = Columns {
                        x: left,
                        step,
                        w: step * 0.66,
                        middle: top + y,
                        half: HALF * u,
                        stub: Some(ink.alpha(0.12)),
                        unit: u,
                    };
                    columns.draw(scene, r, full, self.floor, colors, 1.0);
                }
                if let Some(y) = d.alone {
                    let at = [left + 3.0 * u, top + y, across - 6.0 * u, 2.5 * u];
                    self.ping_bar(scene, r.ping, at, ink);
                }
                if let Some(y) = d.rates {
                    let line = self.rate_line();
                    let room = self.beside_room() * k;
                    let x = left + across - room;
                    self.write_rate(pen, scene, &up.0, (x, top + y), up.1);
                    self.write_rate(pen, scene, &down.0, (x, top + y + line), down.1);
                    if room > 0.0 {
                        let w = BESIDE_W * k;
                        let at = [left + across - w, top + y - line / 2.0, w, 2.0 * line];
                        self.ping_upright(scene, r.ping, at, ink);
                    }
                }
                if let Some(y) = d.bars {
                    let x = center.x - BARS_W * u / 2.0;
                    let h = BARS_H * u;
                    self.ping_bars(scene, r, (x, top + y + h), h, u, pen.theme);
                }
            }
        }
    }
}

/// How many of a signal's bars a ping of `quality` lights: one at the
/// least, for an answer.
fn signal(quality: f32) -> usize {
    1 + (quality * BARS as f32).min(BARS as f32 - 1.0) as usize
}

/// How far the sweep `since` seconds after an answer lights bar `i`, from
/// 0 to 1 at its crest.
fn sweep(since: f32, i: usize) -> f32 {
    (1.0 - (since * SWEEP_SPEED - i as f32 - 0.5).abs() / SWEEP_CREST).max(0.0)
}

/// A box from `(x, y)`, `w` by `h`, with round ends.
pub(super) fn bar(x: f32, y: f32, w: f32, h: f32, color: Rgba) -> RoundedRect {
    RoundedRect {
        p0: Point::new(x, y),
        p1: Point::new(x + w, y + h),
        radii: [w.min(h) / 2.0; 4],
        color,
    }
}

/// A run of columns, a second each: from `x`, where the one sliding out
/// starts, each `step` after the one before and `w` wide, upload rising
/// from `middle` and download hanging from it, `half` at the most each,
/// and a faint stub at each place where `stub` is, `unit` the stub's scale
/// and the gap's at the middle line.
pub(super) struct Columns {
    pub(super) x: f32,
    pub(super) step: f32,
    pub(super) w: f32,
    pub(super) middle: f32,
    pub(super) half: f32,
    pub(super) stub: Option<Rgba>,
    pub(super) unit: f32,
}

impl Columns {
    /// Where column `k` starts, scrolled `shift` of a place left: the
    /// newest, last, slides in from the right as the oldest slides out.
    pub(super) fn x(&self, k: usize, shift: f32) -> f32 {
        self.x + (k as f32 + 1.0 - shift) * self.step
    }

    /// The seconds of `r`, upload and download alike filled to `full`, from
    /// `floor`, in `colors`, down and up, at `fade`.
    pub(super) fn draw(
        &self,
        scene: &mut Scene,
        r: &Reading,
        full: f32,
        floor: f32,
        colors: (Rgba, Rgba),
        fade: f32,
    ) {
        let n = r.seconds.len().saturating_sub(1);
        let u = self.unit;
        for (k, second) in r.seconds.iter().enumerate() {
            let x = self.x(k, r.shift);
            let f = fade
                * match k {
                    k if k == n => r.shift,
                    0 => 1.0 - r.shift,
                    _ => 1.0,
                };
            let column = |y: f32, h: f32, color: Rgba| bar(x, y, self.w, h, color);
            if let Some(stub) = self.stub {
                scene.push(column(self.middle - 1.5 * u, 3.0 * u, stub.faded(f)));
            }
            let Some((down, up)) = *second else {
                continue;
            };
            let (lu, ld) = (level(up, full, floor), level(down, full, floor));
            if lu > 0.0 {
                let h = self.half * lu;
                scene.push(column(self.middle - 0.5 * u - h, h, colors.1.faded(f)));
            }
            if ld > 0.0 {
                let y = self.middle + 0.5 * u;
                scene.push(column(y, self.half * ld, colors.0.faded(f)));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::Palette;
    use super::*;
    use crate::config::Config;
    use crate::testing::with_pen;
    use crate::widgets::Widget;

    fn net(orientation: Orientation, room: f32, style: PingStyle) -> Net {
        let mut c = Config::default().net;
        c.ping_style = style;
        let fit = Fit::new(orientation, room);
        with_pen(|pen| Net::new(&c, fit, 12.0, pen.fonts))
    }

    const STYLES: [PingStyle; 3] = [PingStyle::Below, PingStyle::Behind, PingStyle::Bars];

    #[test]
    fn its_pieces_follow_each_other_along_the_bar_and_fill_its_length() {
        for style in STYLES {
            let n = net(Orientation::Horizontal, 28.0, style);
            let a = n.along();
            assert_eq!(n.length, a.length);
            let starts = [
                a.histogram,
                a.rates.map(|end| end - n.rate_w),
                a.beside,
                a.bars,
            ];
            let starts: Vec<f32> = starts.into_iter().flatten().collect();
            assert!(starts.windows(2).all(|w| w[0] < w[1]), "{style:?}: {a:?}");
            assert_eq!(a.beside.is_some(), style == PingStyle::Behind);
            assert_eq!(a.bars.is_some(), style == PingStyle::Bars);
        }
        let below = net(Orientation::Horizontal, 28.0, PingStyle::Below).length;
        let bars = net(Orientation::Horizontal, 28.0, PingStyle::Bars).length;
        assert!(bars > below, "the bars take room of their own");
    }

    #[test]
    fn a_thin_bar_shrinks_it_and_a_thick_one_leaves_it_as_it_is() {
        let full = net(Orientation::Horizontal, 40.0, PingStyle::Below);
        let thin = net(Orientation::Horizontal, 16.0, PingStyle::Below);
        assert_eq!(full.k, 1.0);
        assert!(thin.k < 0.7 && thin.length < full.length, "{}", thin.k);
        let side = net(Orientation::Vertical, 28.0, PingStyle::Below);
        assert!(side.across <= 24.0, "the histogram takes the room there is");
    }

    #[test]
    fn every_style_draws_inside_its_room_on_either_bar() {
        for orientation in [Orientation::Horizontal, Orientation::Vertical] {
            for room in [16.0, 28.0] {
                for style in STYLES {
                    let n = net(orientation, room, style);
                    let center = Point::new(100.0, 100.0);
                    let mut scene = Scene::new();
                    for ping in [None, Some(None), Some(Some(13.0)), Some(Some(150.0))] {
                        let r = Reading {
                            ping,
                            ..Reading::example(n.seconds, 3.4, true)
                        };
                        with_pen(|pen| n.draw_bar(&mut scene, center, pen, &r));
                    }
                    let (along, across) = (n.length / 2.0 + 0.5, room / 2.0);
                    let (hx, hy) = match orientation {
                        Orientation::Horizontal => (along + STEP, across),
                        Orientation::Vertical => (across, along),
                    };
                    for s in &scene.shapes {
                        let [p0, p1] = s.bounds();
                        let inside = p0.x >= center.x - hx
                            && p1.x <= center.x + hx
                            && p0.y >= center.y - hy
                            && p1.y <= center.y + hy;
                        assert!(inside, "{orientation:?} {room} {style:?}: {p0:?} {p1:?}");
                    }
                }
            }
        }
    }

    /// A ping that lights all four bars.
    const QUICK: Option<Option<f32>> = Some(Some(5.0));

    /// The colours of the signal's bars, from the left, for `ping` answered
    /// `since` seconds before.
    fn bars(ping: Option<Option<f32>>, since: Option<f32>) -> Vec<Rgba> {
        let n = net(Orientation::Horizontal, 28.0, PingStyle::Bars);
        let r = Reading {
            ping,
            answered: since,
            ..Reading::default()
        };
        let mut scene = Scene::new();
        n.ping_bars(&mut scene, &r, (0.0, 10.0), 10.0, 1.0, &Theme::builtin());
        scene.shapes.iter().map(|s| s.color()).collect()
    }

    /// How far `c` is from the text's colour, which the sweep lights a bar
    /// toward.
    fn from_text(c: Rgba) -> u32 {
        let t = Theme::builtin().on_surface;
        [(c.r, t.r), (c.g, t.g), (c.b, t.b), (c.a, t.a)]
            .iter()
            .map(|&(a, b)| u32::from(a.abs_diff(b)))
            .sum()
    }

    #[test]
    fn an_answer_sweeps_the_lit_bars_from_the_left() {
        let rest = bars(QUICK, None);
        assert_eq!(rest, [rest[0]; BARS], "all four lit, in one colour");
        let early = bars(QUICK, Some(0.05));
        assert!(from_text(early[0]) < from_text(rest[0]), "{early:?}");
        assert!(from_text(early[0]) < from_text(early[3]), "{early:?}");
        let late = bars(QUICK, Some(0.35));
        assert!(from_text(late[3]) < from_text(late[0]), "{late:?}");
        assert_eq!(late[0], rest[0], "the first is behind it");
    }

    #[test]
    fn the_sweep_is_gone_after_0_6_s() {
        let rest = bars(QUICK, None);
        for since in [SWEEP, 0.7, 5.0] {
            assert_eq!(bars(QUICK, Some(since)), rest, "{since}");
        }
        let n = net(Orientation::Horizontal, 28.0, PingStyle::Bars);
        super::super::traffic::pinged(Some(5.0));
        assert!(n.moving());
        let start = std::time::Instant::now();
        assert!(crate::testing::until(|| !n.moving()));
        // Give or take the waits between two looks.
        let over = start.elapsed().as_secs_f32();
        assert!((SWEEP - 0.05..SWEEP + 0.2).contains(&over), "{over}");
    }

    #[test]
    fn a_lost_ping_blinks_the_bars_red_and_leaves_them_faint() {
        let bad = Palette::default().bad;
        let alphas = |since| -> Vec<u8> {
            let colors = bars(Some(None), since);
            assert!(colors.iter().all(|c| c.alpha(1.0) == bad), "{colors:?}");
            colors.iter().map(|c| c.a).collect()
        };
        assert_eq!(alphas(Some(0.0)), [bad.alpha(LOST_BLINK).a; BARS]);
        let fading = alphas(Some(BLINK / 2.0))[0];
        assert!(fading < bad.alpha(LOST_BLINK).a && fading > bad.alpha(LOST).a);
        for since in [Some(BLINK), Some(3.0), None] {
            assert_eq!(alphas(since), [bad.alpha(LOST).a; BARS], "{since:?}");
        }
    }

    /// The thin bar and the upright one show no answer coming back, and
    /// without the ping, nothing shows it.
    #[test]
    fn only_bars_move() {
        let nets = STYLES.map(|style| net(Orientation::Horizontal, 28.0, style));
        let mut c = Config::default().net;
        (c.ping, c.ping_style) = (false, PingStyle::Bars);
        let fit = Fit::new(Orientation::Horizontal, 28.0);
        let unpinged = with_pen(|pen| Net::new(&c, fit, 12.0, pen.fonts));
        super::super::traffic::pinged(Some(5.0));
        for (style, n) in STYLES.iter().zip(&nets) {
            assert_eq!(n.moving(), *style == PingStyle::Bars, "{style:?}");
        }
        assert!(!unpinged.moving());
    }

    #[test]
    fn a_quicker_ping_lights_more_of_the_signal_s_bars() {
        assert_eq!(signal(0.0), 1);
        assert_eq!(signal(0.3), 2);
        assert_eq!(signal(1.0), BARS);
    }

    #[test]
    fn the_newest_column_slides_in_as_the_oldest_slides_out() {
        let c = Columns {
            x: 10.0,
            step: 3.0,
            w: 2.0,
            middle: 0.0,
            half: 5.0,
            stub: None,
            unit: 1.0,
        };
        assert_eq!(c.x(0, 1.0), 10.0);
        assert_eq!(c.x(12, 1.0), 10.0 + 36.0);
        assert_eq!(c.x(12, 0.0), 10.0 + 39.0);
    }
}
