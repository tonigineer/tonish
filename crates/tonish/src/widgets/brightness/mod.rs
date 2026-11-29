//! The monitors' brightness, each monitor's set on its own: on the bar, a
//! sun and the level of the monitor the bar is on, which a wheel over it
//! turns; on its panel, a slider for each monitor, which a message opens
//! too where no bar holds the widget. An external monitor's is set over
//! DDC/CI, which tonish speaks itself on the monitor's I²C bus rather than
//! run `ddcutil`: a step takes 72 ms so, and 0.29 s through `ddcutil
//! setvcp`, as measured on a PG27UQR on an NVIDIA card. A laptop's own
//! screen's is set through its backlight.

mod backlight;
mod ddc;
mod find;
#[cfg(test)]
mod made_up;
mod reader;

use std::cell::RefCell;
use std::time::Duration;

use jiff::Zoned;
use renderer::{Point, Rgba, RoundedRect, Scene};

use super::sheet::{self, BAND, INSET, PAD, Sheet};
use super::{Align, Fit, Pen, Pressed, Widget, grown};
use crate::config::BrightnessSettings;
use crate::fonts::{Face, Family, Fonts};
use crate::icons::symbols::{Symbol, Symbols};
use crate::panel::Orientation;
use crate::units::percent;
use reader::{Monitor, Why};
pub(crate) use reader::{ask, changed, follow, monitors, show, step, wait_found, want};
#[cfg(test)]
pub(crate) use reader::{read_asked, stand_in};

pub const NAME: &str = "brightness";

/// Along the bar at the shipped size: the room after the sun, and at
/// either end.
const GAP: f32 = 5.0;
const ROOM: f32 = 6.0;
/// The panel at the shipped size: its width, as the other panels with two
/// figures have it; a monitor's row; the room above the first row and
/// under the last, inside the tile; and under the tile.
const WIDTH: f32 = sheet::PAIR_WIDTH;
const ROW: f32 = 44.0;
const TILE_FOOT: f32 = 6.0;
const FOOT: f32 = 16.0;

#[derive(Clone, Debug, PartialEq)]
pub struct Brightness {
    /// The bar's text size, which the panel grows with.
    size: f32,
    /// What fitting the bar scales it by.
    k: f32,
    /// The box the sun fills.
    side: f32,
    length: f32,
    orientation: Orientation,
    percent: bool,
    /// How far a wheel's notch turns a monitor, as a share of its most.
    step: f32,
    /// The monitor the bar is on, by its connector's name, whose level the
    /// bar shows and the wheel turns.
    monitor: String,
    /// The monitor whose track is being dragged, by its name, which stays
    /// the same should the rows change under the drag.
    held: RefCell<Option<String>>,
    /// Drawn on the settings, where a widget no bar holds shows made-up
    /// monitors while its reader rests.
    stand_in: bool,
}

/// What a press or the wheel on the panel lands on, by the monitor's place
/// among the rows.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Hit {
    /// A monitor's track, at a share of its most.
    Track(usize, f32),
    /// Anywhere else on a monitor's row.
    Row(usize),
}

/// Where the panel's parts are down, at the shipped size, for `n`
/// monitors: the tile of rows, and each row's middle. The panel's size
/// depends on `n` alone, so that the card never resizes as the levels
/// arrive. Both drawing and finding what a press lands on read it.
struct Layout {
    tile: (f32, f32),
    rows: Vec<f32>,
}

impl Layout {
    fn of(n: usize) -> Self {
        let rows = (0..n)
            .map(|i| BAND + TILE_FOOT + ROW * (i as f32 + 0.5))
            .collect();
        let bottom = BAND + n.max(1) as f32 * ROW + 2.0 * TILE_FOOT;
        Layout {
            tile: (BAND, bottom),
            rows,
        }
    }

    fn bottom(&self) -> f32 {
        self.tile.1 + FOOT
    }
}

impl Why {
    /// What a monitor's row says in place of its track.
    fn says(self) -> &'static str {
        match self {
            Why::Finding => "Finding…",
            Why::NoDdc => "No DDC/CI",
            Why::NoAccess => "No access to I²C",
            Why::NoI2cDev => "i2c-dev isn't loaded",
            Why::NoLogind => "No logind to set its backlight",
        }
    }
}

impl Brightness {
    pub fn new(
        settings: &BrightnessSettings,
        symbols: &Symbols,
        size: f32,
        fit: Fit,
        fonts: &mut Fonts,
    ) -> Self {
        let sun = symbols.side;
        let k = fit.scale(sun.max(size * super::LINE));
        let percent_w = fonts.measure(Face::Of(Family::Sans), "100%", size).ceil() * k;
        let horizontal = fit.orientation == Orientation::Horizontal;
        let length = if horizontal && settings.percent {
            (sun + GAP + 2.0 * ROOM) * k + percent_w
        } else {
            (sun + 2.0 * ROOM) * k
        };
        Self {
            size,
            k,
            side: symbols.side,
            length,
            orientation: fit.orientation,
            percent: settings.percent,
            step: settings.step / 100.0,
            monitor: String::new(),
            held: RefCell::new(None),
            stand_in: false,
        }
    }

    pub(crate) fn stand_in(&mut self) {
        self.stand_in = true;
    }

    pub(crate) fn set_monitor(&mut self, name: &str) {
        self.monitor = name.to_owned();
    }

    /// The monitors as read, or made-up ones while it stands in on the
    /// settings and no bar holds the widget.
    fn monitors(&self) -> Vec<Monitor> {
        if self.stand_in && !reader::followed() {
            return reader::sample();
        }
        monitors()
    }

    /// The monitor the bar is on: its own, or the first made-up one while
    /// it stands in.
    fn own<'m>(&self, monitors: &'m [Monitor]) -> Option<&'m Monitor> {
        (monitors.iter())
            .find(|m| m.name == self.monitor)
            .or_else(|| monitors.first().filter(|_| self.stand_in))
    }

    pub(crate) fn across(&self) -> f32 {
        self.side.max(self.size * super::LINE) * self.k
    }

    fn g(&self, v: f32) -> f32 {
        grown(self.size, v)
    }

    /// A row's track, across, on the panel whose top left is `p0`, as the
    /// sound's volumes have theirs.
    fn track(&self, p0: Point) -> (f32, f32) {
        let left = p0.x + self.g(INSET + PAD + 34.0);
        let right = p0.x + self.g(WIDTH - INSET - PAD - 44.0);
        (left, right)
    }

    /// The share of its most that `x` is along a track.
    fn along(&self, x: f32, p0: Point) -> f32 {
        let (t0, t1) = self.track(p0);
        ((x - t0) / (t1 - t0)).clamp(0.0, 1.0)
    }

    fn hit(&self, monitors: &[Monitor], at: Point, p0: Point) -> Option<Hit> {
        let (left, right) = (p0.x + self.g(INSET), p0.x + self.g(WIDTH - INSET));
        if at.x < left || at.x > right {
            return None;
        }
        let layout = Layout::of(monitors.len());
        let i = (layout.rows.iter())
            .position(|&middle| (at.y - p0.y - self.g(middle)).abs() <= self.g(ROW / 2.0))?;
        let (t0, t1) = self.track(p0);
        let on_track = at.x >= t0 - self.g(6.0) && at.x <= t1 + self.g(6.0);
        if on_track && monitors[i].level.is_ok() {
            return Some(Hit::Track(i, self.along(at.x, p0)));
        }
        Some(Hit::Row(i))
    }

    fn draw_card(
        &self,
        scene: &mut Scene,
        p0: Point,
        fade: f32,
        pointer: Option<Point>,
        pen: &mut Pen,
    ) {
        let monitors = self.monitors();
        let mut s = Sheet::new(scene, pen, p0, self.size, fade).wide(WIDTH);
        let (left, right) = (s.left(), s.right());
        let (face, big) = (Family::Sans.into(), s.g(sheet::PAIR_BIG));
        let theme = s.pen.theme;
        let figures = figures(&monitors);
        let pair: Vec<sheet::PairFigure> = (monitors.iter().zip(&figures))
            .zip([theme.primary, theme.secondary])
            .map(|((m, (figure, under)), color)| {
                (m.name.as_str(), figure.as_str(), under.as_str(), color)
            })
            .collect();
        let count = match monitors.len() {
            1 => "1 monitor".to_owned(),
            n => format!("{n} monitors"),
        };
        s.band((Symbol::Sun, "Brightness", Some(&count)), &pair, face, big);

        let layout = Layout::of(monitors.len());
        s.tile(left, right, layout.tile.0, layout.tile.1);
        let lit = pointer.and_then(|at| self.hit(&monitors, at, p0));
        let held = self.held.borrow().clone();
        // Each row in its figure's colour on the band, the two alternating
        // down the rows past the band's two.
        let colors = [theme.primary, theme.secondary];
        for (i, (m, &middle)) in monitors.iter().zip(&layout.rows).enumerate() {
            let hover = matches!(lit, Some(Hit::Track(k, _)) if k == i);
            let held = held.as_deref() == Some(m.name.as_str());
            self.draw_row(&mut s, m, middle, colors[i % 2], (hover, held));
        }
    }

    /// Monitor `m`'s row, its middle `middle` down at the shipped size, in
    /// `color`: a monitor in its square, its name over its track with its
    /// model after it, fainter, and its level at the right; or, without a
    /// level, greyed and saying why in the track's place.
    fn draw_row(
        &self,
        s: &mut Sheet,
        m: &Monitor,
        middle: f32,
        color: Rgba,
        (hover, held): (bool, bool),
    ) {
        let middle = s.p0.y + s.g(middle);
        let left = s.left() + s.g(PAD);
        let level = m.level.ok();
        let side = s.g(26.0);
        let c = Point::new(left + side / 2.0, middle);
        s.scene.push(RoundedRect {
            p0: Point::new(c.x - side / 2.0, c.y - side / 2.0),
            p1: Point::new(c.x + side / 2.0, c.y + side / 2.0),
            radii: [s.g(8.0); 4],
            color: s.ink(0.05),
        });
        let ink = match level {
            Some(_) => s.faded(color),
            None => s.ink(0.35),
        };
        s.pen.icon(s.scene, Symbol::Display, c, s.g(16.0), ink);

        let (t0, t1) = self.track(s.p0);
        let small = s.g(9.5);
        let y = middle - s.g(5.0);
        let name = s.pen.fit_in(Family::Sans, &m.name, t1 - t0, small);
        let ink = s.ink(if level.is_some() { 0.75 } else { 0.45 });
        let at = Point::new(t0, y);
        s.pen.write(s.scene, &name, at, Align::Start, small, ink);
        let after = t0 + s.pen.width(&name, small) + s.g(5.0);
        if !m.model.is_empty() && after < t1 - s.g(20.0) {
            let model = format!("· {}", m.model);
            let model = s.pen.fit_in(Family::Sans, &model, t1 - after, small);
            let ink = s.ink(0.4);
            let at = Point::new(after, y);
            s.pen.write(s.scene, &model, at, Align::Start, small, ink);
        }
        let y = middle + s.g(6.0);
        let size = s.g(12.0);
        let lift = s.pen.capitals(0.0, size);
        let figure_at = Point::new(s.right() - s.g(PAD), middle - lift);
        let Some(level) = level else {
            let why = m.level.err().map_or("", Why::says);
            let ink = s.ink(0.4);
            let at = Point::new(t0, y + s.g(4.0) - s.pen.capitals(0.0, small));
            s.pen.write(s.scene, why, at, Align::Start, small, ink);
            let ink = s.ink(0.35);
            s.pen.write(s.scene, "–", figure_at, Align::End, size, ink);
            return;
        };
        // The track in the slider's look the settings chose, as the
        // sound's are.
        let mut tinted = s.pen.theme.clone();
        tinted.primary = color;
        let ink = crate::looks::Ink::new(&tinted, s.fade);
        let at = Point::new(t0, y - crate::looks::SLIDER / 2.0);
        let look = s.pen.controls.slider;
        let along = level.share();
        crate::looks::slider(s.scene, look, at, t1 - t0, along, hover, held, ink);
        let ink = s.ink(0.9);
        s.pen
            .write(s.scene, &percent(along), figure_at, Align::End, size, ink);
    }
}

/// The band's figures, the first two monitors', as a band holds two: each
/// one's level over its model, or a dash over why it has none.
fn figures(monitors: &[Monitor]) -> Vec<(String, String)> {
    (monitors.iter().take(2))
        .map(|m| match m.level {
            Ok(l) => (percent(l.share()), m.model.clone()),
            Err(why) => ("–".to_owned(), why.says().to_owned()),
        })
        .collect()
}

impl Widget for Brightness {
    fn name(&self) -> &'static str {
        NAME
    }

    fn length(&self) -> f32 {
        self.length
    }

    fn draw(&self, scene: &mut Scene, center: Point, pen: &mut Pen) {
        let monitors = self.monitors();
        let level = self.own(&monitors).and_then(|m| m.level.ok());
        let side = self.side * self.k;
        let rest = pen.icons.rest(pen.theme);
        let horizontal = self.orientation == Orientation::Horizontal;
        let c = if horizontal && self.percent {
            Point::new(
                center.x - self.length / 2.0 + (ROOM * self.k) + side / 2.0,
                center.y,
            )
        } else {
            center
        };
        // Faded while its monitor has no level to turn.
        let color = if level.is_some() {
            rest
        } else {
            rest.faded(0.5)
        };
        pen.icon(scene, Symbol::Sun, c, side, color);
        if !horizontal || !self.percent {
            return;
        }
        let size = self.size * self.k;
        let text = level.map_or_else(|| "–".to_owned(), |l| percent(l.share()));
        let x = c.x + side / 2.0 + GAP * self.k;
        let at = Point::new(x, center.y - pen.capitals(0.0, size));
        pen.write(scene, &text, at, Align::Start, size, pen.theme.on_surface);
    }

    fn show(&self, _now: &Zoned) -> String {
        show(&self.monitors())
    }

    /// Where the other panels with two figures have it, grown as the panel
    /// is.
    fn panel_button(&self) -> (f32, f32) {
        let (x, y) = sheet::PAIR_BUTTON;
        (self.g(x), self.g(y))
    }

    fn panel_size(&self) -> (f32, f32) {
        let layout = Layout::of(self.monitors().len());
        (self.g(WIDTH), self.g(layout.bottom()))
    }

    /// Its own monitor's level, then the others'.
    fn hover(&self, _now: &Zoned) -> Option<super::Hover> {
        use super::hover::{Mark, Tone};
        let monitors = self.monitors();
        let figure = |m: &Monitor| match m.level {
            Ok(l) => percent(l.share()),
            Err(_) => "none".to_owned(),
        };
        let own = self.own(&monitors)?;
        let tone = if own.level.is_ok() {
            Tone::Accent
        } else {
            Tone::Faint
        };
        let mut h = super::Hover::lead(Mark::Symbol(Symbol::Sun), tone, &own.name, figure(own))
            .titled("Brightness");
        for m in monitors.iter().filter(|m| m.name != own.name) {
            let tone = if m.level.is_ok() {
                Tone::Second
            } else {
                Tone::Faint
            };
            h = h.fact(Mark::Symbol(Symbol::Display), tone, &m.name, figure(m));
        }
        Some(h)
    }

    fn draw_panel(
        &self,
        scene: &mut Scene,
        [p0, _]: [Point; 2],
        fade: f32,
        pointer: Option<Point>,
        pen: &mut Pen,
    ) {
        if let (Some(name), Some(at)) = (self.held.borrow().as_deref(), pointer) {
            reader::set(name, self.along(at.x, p0));
        }
        if fade > 0.0 {
            self.draw_card(scene, p0, fade, pointer, pen);
        }
    }

    fn press_panel(&self, at: Point, [p0, _]: [Point; 2], button: engine::Button) -> Pressed {
        if button != engine::Button::Left {
            return Pressed::Nothing;
        }
        let monitors = self.monitors();
        let Some(Hit::Track(i, share)) = self.hit(&monitors, at, p0) else {
            return Pressed::Nothing;
        };
        let name = monitors[i].name.clone();
        reader::set(&name, share);
        *self.held.borrow_mut() = Some(name);
        Pressed::Redraw
    }

    fn pressable(&self, at: Point, [p0, _]: [Point; 2]) -> bool {
        matches!(self.hit(&self.monitors(), at, p0), Some(Hit::Track(..)))
    }

    fn release_panel(&self) {
        *self.held.borrow_mut() = None;
    }

    fn panel_closed(&self) {
        *self.held.borrow_mut() = None;
    }

    /// Its own monitor, a step a notch.
    fn scroll(&self, steps: f32) {
        step(&self.monitor, -steps.signum() * self.step);
    }

    /// Over a monitor's row, that monitor, a step a notch, as on the bar.
    fn scroll_panel(&self, at: Point, [p0, _]: [Point; 2], steps: f32) -> bool {
        let monitors = self.monitors();
        let (Some(Hit::Track(i, _)) | Some(Hit::Row(i))) = self.hit(&monitors, at, p0) else {
            return false;
        };
        step(&monitors[i].name, -steps.signum() * self.step)
    }

    /// For the tracks lit under the pointer, and the drag.
    fn follows_pointer(&self) -> bool {
        true
    }

    /// The thread nudges the shell as the levels change.
    fn next_change(&self, _now: &Zoned) -> Option<Duration> {
        None
    }
}

#[cfg(test)]
mod tests {
    use engine::Button;

    use super::made_up::percent;
    use super::*;
    use crate::config::Config;
    use crate::testing::with_pen;

    /// The widget on a bar along the top, at the shipped size.
    fn brightness() -> Brightness {
        let config = Config::default();
        let symbols = Symbols::from_config(&config);
        let fit = Fit::new(Orientation::Horizontal, config.bar.thickness);
        let size = config.font.size;
        with_pen(|pen| Brightness::new(&config.brightness, &symbols, size, fit, pen.fonts))
    }

    /// The panel at the top left of its surface.
    fn rect(w: &Brightness) -> [Point; 2] {
        let (width, height) = w.panel_size();
        [Point::new(0.0, 0.0), Point::new(width, height)]
    }

    /// The point `share` along row `i`'s track, of `n` rows.
    fn on_track(w: &Brightness, (i, n): (usize, usize), share: f32) -> Point {
        let (t0, t1) = w.track(Point::new(0.0, 0.0));
        Point::new(t0 + share * (t1 - t0), Layout::of(n).rows[i] + 6.0)
    }

    fn draw(w: &Brightness, pointer: Option<Point>) -> Scene {
        let mut scene = Scene::new();
        with_pen(|pen| w.draw_panel(&mut scene, rect(w), 1.0, pointer, pen));
        scene
    }

    fn levels() -> String {
        show(&monitors())
    }

    fn figure(figure: &str, under: &str) -> (String, String) {
        (figure.to_owned(), under.to_owned())
    }

    /// Each over its model, and a dash over why where one has no level.
    #[test]
    fn the_band_shows_the_first_two_monitors_levels() {
        let monitor = |name: &str, model: &str, level| Monitor {
            name: name.into(),
            model: model.into(),
            level,
        };
        let three = [
            monitor("DP-1", "PG27UQR", Ok(percent(80))),
            monitor("DP-3", "ROG XG27UQR", Ok(percent(65))),
            monitor("HDMI-A-1", "", Ok(percent(40))),
        ];
        let first_two = [figure("80%", "PG27UQR"), figure("65%", "ROG XG27UQR")];
        assert_eq!(figures(&three), first_two);
        assert_eq!(figures(&three[..1]), [figure("80%", "PG27UQR")]);
        let headless = [monitor("HEADLESS-1", "", Err(Why::NoDdc))];
        assert_eq!(figures(&headless), [figure("–", "No DDC/CI")]);
    }

    /// Where the press lands along it; and a press on a row beside its
    /// track sets nothing.
    #[test]
    fn a_press_on_a_row_s_track_sets_that_monitor_alone() {
        stand_in(&[("DP-1", Some(50)), ("DP-3", Some(50))]);
        let w = brightness();
        let at = on_track(&w, (1, 2), 0.75);
        assert!(w.pressable(at, rect(&w)));
        assert_eq!(w.press_panel(at, rect(&w), Button::Left), Pressed::Redraw);
        assert_eq!(levels(), "DP-1 50% DP-3 75%");
        w.release_panel();
        let square = Point::new(INSET + PAD + 13.0, Layout::of(2).rows[0]);
        assert!(!w.pressable(square, rect(&w)));
        assert_eq!(
            w.press_panel(square, rect(&w), Button::Left),
            Pressed::Nothing
        );
        assert_eq!(levels(), "DP-1 50% DP-3 75%");
    }

    /// Wherever the pointer goes down the panel, as a drag strays off its
    /// row, and to the end past either end of the track.
    #[test]
    fn a_held_track_follows_the_pointer_until_the_release() {
        stand_in(&[("DP-1", Some(50)), ("DP-3", Some(50))]);
        let w = brightness();
        w.press_panel(on_track(&w, (0, 2), 0.5), rect(&w), Button::Left);
        let off_its_row = Point::new(on_track(&w, (0, 2), 0.8).x, 200.0);
        draw(&w, Some(off_its_row));
        assert_eq!(levels(), "DP-1 80% DP-3 50%");
        draw(&w, Some(Point::new(w.g(WIDTH), 0.0)));
        assert_eq!(levels(), "DP-1 100% DP-3 50%");
        w.release_panel();
        draw(&w, Some(on_track(&w, (0, 2), 0.2)));
        assert_eq!(levels(), "DP-1 100% DP-3 50%");
    }

    /// Its row keeps its place, with the words of [`Why::says`] where its
    /// track would be, which a press then sets nothing on.
    #[test]
    fn a_monitor_without_a_level_has_no_track_and_says_why() {
        stand_in(&[("DP-1", Some(50)), ("DP-3", None)]);
        let w = brightness();
        let at = on_track(&w, (1, 2), 0.5);
        assert!(!w.pressable(at, rect(&w)));
        assert_eq!(w.press_panel(at, rect(&w), Button::Left), Pressed::Nothing);
        assert_eq!(levels(), "DP-1 50% DP-3 none");
        let scene = draw(&w, None);
        let (t0, t1) = w.track(Point::new(0.0, 0.0));
        // What is drawn in the lower half of row `i`, under its name.
        let under = |i: usize| {
            let middle = Layout::of(2).rows[i];
            (scene.shapes.iter())
                .filter(move |s| {
                    let [a, b] = s.bounds();
                    (middle..middle + ROW / 2.0).contains(&((a.y + b.y) / 2.0))
                })
                .map(|s| (s.bounds(), s.coverage().is_some()))
        };
        let tracks = |i| {
            under(i)
                .filter(|([a, b], _)| b.x - a.x > 0.9 * (t1 - t0))
                .count()
        };
        assert!(tracks(0) > 0);
        assert_eq!(tracks(1), 0);
        let words = with_pen(|pen| pen.width(Why::NoDdc.says(), 9.5));
        let said = under(1).any(|([a, b], text)| {
            text && (a.x - t0).abs() < 2.0 && (b.x - a.x - words).abs() < 2.0
        });
        assert!(said, "{:?}", under(1).collect::<Vec<_>>());
    }

    /// Its depth goes by how many monitors there are, so that the card
    /// never resizes as they are found, and what it draws stays inside it.
    #[test]
    fn the_panel_keeps_its_size_as_the_levels_arrive() {
        follow(false, vec!["DP-1".into(), "DP-3".into()]);
        let w = brightness();
        let finding = w.panel_size();
        let lowest =
            |scene: Scene| (scene.shapes.iter()).fold(0.0f32, |y, s| y.max(s.bounds()[1].y));
        assert!(lowest(draw(&w, None)) <= finding.1);
        stand_in(&[("DP-1", Some(80)), ("DP-3", None)]);
        assert_eq!(w.panel_size(), finding);
        assert!(lowest(draw(&w, None)) <= finding.1);
        follow(false, vec!["DP-1".into(), "DP-3".into(), "HDMI-A-1".into()]);
        assert_eq!(w.panel_size(), (finding.0, finding.1 + ROW));
    }
}
