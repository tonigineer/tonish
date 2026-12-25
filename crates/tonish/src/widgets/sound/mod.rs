//! Sound: on the bar, a speaker and the volume of the output in use, which
//! a wheel over it turns; on its panel, the output's and the input's volume,
//! each with a button that mutes it, each app's that plays, and the output
//! and the input in use, each a field that unrolls the others to choose
//! from.

pub mod indicator;
mod pulse;

use std::cell::Cell;
use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use jiff::Zoned;
use renderer::{Bitmap, Point, Rgba, RoundedRect, Scene, Shape, Window};
use tracing::info;

use super::icon_badge::{self, Inside};
use super::sheet::{self, BAND, INSET, PAD, SPACE, Sheet};
use super::{Align, Fit, Pen, Pressed, Widget, grown};
use crate::changes::Value;
use crate::config;
use crate::fonts::{Face, Family, Fonts};
use crate::icons::symbols::{Symbol, Symbols};
use crate::icons::{self, Icon};
use crate::motion::ease;
use crate::panel::Orientation;
use crate::units::volume;
use pulse::{Audio, Device, Face as InUse, Kind, Use};
pub(crate) use pulse::{Target, Want, ceilings, changed, follow};
#[cfg(test)]
pub(crate) use pulse::{level, stand_in, wanted};

pub const NAME: &str = "sound";

/// Along the bar at the shipped size: the room after the speaker, and at
/// either end.
const GAP: f32 = 5.0;
const ROOM: f32 = 6.0;
/// The microphone before the speaker while an app hears it, in orange, as
/// phones mark an app that hears the microphone, whatever the colour
/// scheme; and the room after it.
const HEARS: u32 = 0xe8894f;
const MIC_ROOM: f32 = 8.0;
/// The most apps shown in the stack on the speaker or the microphone.
const MOST_BADGES: usize = 3;
/// The panel at the shipped size: its width, as the other panels with two
/// figures have it; a volume's row; a device's; the room for a tile's title
/// above its rows, and under its last; and under the last tile.
const WIDTH: f32 = sheet::PAIR_WIDTH;
const VOLUME: f32 = 44.0;
const TITLE: f32 = 30.0;
const TILE_FOOT: f32 = 6.0;
const FOOT: f32 = 16.0;
/// A device's field at the shipped size: its row, the field in it, and
/// each choice in the menu that grows out of it, with the room round them.
const FIELD_ROW: f32 = 46.0;
const FIELD: f32 = 38.0;
const OPTION: f32 = 32.0;
const LIST_PAD: f32 = 5.0;
/// A volume's row at the shipped size: the room its figure takes at the
/// right; and the button at the right of the output's that sets its
/// ceiling, as wide as "Set as 100%" needs, with the room before it.
const FIGURE: f32 = 44.0;
const CEILING: (f32, f32) = (84.0, 10.0);
/// How long the menu takes to grow out of its field, and back into it.
const UNROLL: Duration = Duration::from_millis(220);
const ROLL_UP: Duration = Duration::from_millis(150);

#[derive(Clone, Debug, PartialEq)]
pub struct Sound {
    /// The bar's text size, which the panel grows with.
    size: f32,
    /// What fitting the bar scales it by.
    k: f32,
    /// The box the speaker and the microphone fill.
    side: f32,
    /// Along the bar, before the zoom, how far a stack of one app's badge,
    /// two and three reaches past the speaker or the microphone, before it
    /// and after it.
    reach: [(f32, f32); MOST_BADGES],
    length: f32,
    orientation: Orientation,
    percent: bool,
    /// How far a wheel's notch turns the volume, and the most the sliders
    /// and the wheel go to, as shares of full.
    step: f32,
    most: f32,
    apps: bool,
    input: bool,
    /// The volume being dragged.
    held: Cell<Option<Target>>,
    /// The devices' menu open, or closing: the outputs' or the inputs',
    /// since when, and whether opening.
    dropdown: Cell<Option<(bool, Instant, bool)>>,
}

/// What a press on the panel lands on.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Hit {
    Mute(Target),
    /// A volume's track, at a share of full.
    Track(Target, f32),
    /// The button that sets the output's ceiling, or resets it.
    Ceiling,
    /// The output's field, or the input's.
    Field(bool),
    /// An output, or an input, by its place in the menu.
    Choice(bool, usize),
    /// Anywhere else while the menu is open, which closes it.
    Away,
}

/// Where the panel's tiles start and end down, at the shipped size; the
/// apps' where the settings show them. The devices' menu floats over them,
/// so that the card, and its surface, keep their size as it opens: a
/// surface resized while it shows flickers.
struct Tiles {
    volume: (f32, f32),
    apps: Option<(f32, f32)>,
    devices: (f32, f32),
    /// The top of the output's field's row, and of the input's where the
    /// settings show it.
    fields: [Option<f32>; 2],
}

impl Tiles {
    fn of(a: &Audio, sound: &Sound) -> Self {
        let rows = if sound.input { 2.0 } else { 1.0 };
        let volume = (BAND, BAND + rows * VOLUME + 2.0 * TILE_FOOT);
        let apps = (sound.apps).then(|| {
            let top = volume.1 + SPACE;
            let n = a.streams.len().max(1) as f32;
            (top, top + TITLE + n * VOLUME + TILE_FOOT)
        });
        let top = apps.map_or(volume.1, |a| a.1) + SPACE;
        let first = top + TITLE;
        let fields = [Some(first), sound.input.then_some(first + FIELD_ROW)];
        Self {
            volume,
            apps,
            devices: (top, first + rows * FIELD_ROW + TILE_FOOT),
            fields,
        }
    }

    fn bottom(&self) -> f32 {
        self.devices.1
    }

    /// The menu of `side`'s devices: its top and its height. It opens with
    /// the device in use over the field, as a menu of a button does, and
    /// as far up or down as the panel leaves room for.
    fn menu(&self, a: &Audio, side: bool) -> Option<(f32, f32)> {
        let field = self.fields[usize::from(!side)]?;
        let (devices, chosen) = a.side(side);
        let h = devices.len().max(1) as f32 * OPTION + 2.0 * LIST_PAD;
        let at = devices.iter().position(|d| d.name == chosen).unwrap_or(0) as f32;
        let middle = field + FIELD_ROW / 2.0;
        let top = middle - LIST_PAD - (at + 0.5) * OPTION;
        let lowest = self.bottom() + FOOT - 10.0 - h;
        Some((top.min(lowest).max(12.0), h))
    }

    /// Every volume's row, by whose it is, with its middle down.
    fn levels(&self, a: &Audio) -> Vec<(Target, f32)> {
        let mut rows = vec![(Target::Output, self.volume.0 + TILE_FOOT + VOLUME * 0.5)];
        if self.fields[1].is_some() {
            rows.push((Target::Input, self.volume.0 + TILE_FOOT + VOLUME * 1.5));
        }
        if let Some((top, _)) = self.apps {
            for (i, s) in a.streams.iter().enumerate() {
                let middle = top + TITLE + VOLUME * (i as f32 + 0.5);
                rows.push((Target::Stream(s.index), middle));
            }
        }
        rows
    }
}

impl Sound {
    pub fn new(
        settings: &config::SoundSettings,
        symbols: &Symbols,
        size: f32,
        fit: Fit,
        fonts: &mut Fonts,
    ) -> Self {
        let speaker = symbols.side;
        let k = fit.scale(speaker.max(size * super::LINE));
        let widest = if settings.most > 100.0 {
            "150%"
        } else {
            "100%"
        };
        let percent_w = fonts.measure(Face::Of(Family::Sans), widest, size).ceil() * k;
        let horizontal = fit.orientation == Orientation::Horizontal;
        let length = if horizontal && settings.percent {
            (speaker + GAP + 2.0 * ROOM) * k + percent_w
        } else {
            (speaker + 2.0 * ROOM) * k
        };
        Self {
            size,
            k,
            side: symbols.side,
            reach: std::array::from_fn(|i| {
                icon_badge::reach(symbols, speaker, fit.orientation, i + 1)
            }),
            length,
            orientation: fit.orientation,
            percent: settings.percent,
            step: settings.step / 100.0,
            most: settings.most / 100.0,
            apps: settings.apps,
            input: settings.input,
            held: Cell::new(None),
            dropdown: Cell::new(None),
        }
    }

    /// The menu open now, and how far, from 0 to 1.
    fn unrolled(&self) -> Option<(bool, f32)> {
        let (side, since, unrolling) = self.dropdown.get()?;
        let e = since.elapsed().as_secs_f32();
        let shown = if unrolling {
            ease(e / UNROLL.as_secs_f32())
        } else {
            1.0 - ease(e / ROLL_UP.as_secs_f32())
        };
        (shown > 0.0).then_some((side, shown))
    }

    /// The menu open or opening, not one closing.
    fn unrolling(&self) -> Option<bool> {
        (self.dropdown.get()).and_then(|(side, _, unrolling)| unrolling.then_some(side))
    }

    fn moving(&self) -> bool {
        self.dropdown.get().is_some_and(|(_, since, unrolling)| {
            since.elapsed() < if unrolling { UNROLL } else { ROLL_UP }
        })
    }

    /// A press on a field: its menu opens, or closes where it was open.
    fn toggle(&self, side: bool) {
        let unrolling = self.unrolling() != Some(side);
        self.dropdown.set(Some((side, Instant::now(), unrolling)));
    }

    fn roll_up(&self) {
        if let Some(side) = self.unrolling() {
            self.dropdown.set(Some((side, Instant::now(), false)));
        }
    }

    pub(crate) fn across(&self) -> f32 {
        self.side.max(self.size * super::LINE) * self.k
    }

    fn g(&self, v: f32) -> f32 {
        grown(self.size, v)
    }

    /// The track of `t`'s volume row, across, on the panel whose top left
    /// is `p0`.
    fn track(&self, p0: Point, t: Target) -> (f32, f32) {
        let left = p0.x + self.g(INSET + PAD + 34.0);
        let right = p0.x + self.g(figure_end(t) - FIGURE);
        (left, right)
    }

    fn hit(&self, a: &Audio, at: Point, p0: Point) -> Option<Hit> {
        let down = |y: f32| p0.y + self.g(y);
        let (left, right) = (p0.x + self.g(INSET), p0.x + self.g(WIDTH - INSET));
        if at.x < left || at.x > right {
            return None;
        }
        let tiles = Tiles::of(a, self);
        // While the menu is open, a press lands on it or closes it.
        if let Some(side) = self.unrolling() {
            return Some(self.on_menu(a, &tiles, side, at, p0).unwrap_or(Hit::Away));
        }
        for (t, middle) in tiles.levels(a) {
            if (at.y - down(middle)).abs() > self.g(VOLUME / 2.0) {
                continue;
            }
            if at.x < left + self.g(PAD + 26.0) {
                return Some(Hit::Mute(t));
            }
            let (c0, c1) = ceiling_button();
            if t == Target::Output && at.x >= p0.x + self.g(c0) && at.x <= p0.x + self.g(c1) {
                return Some(Hit::Ceiling);
            }
            let (t0, t1) = self.track(p0, t);
            if at.x >= t0 - self.g(6.0) && at.x <= t1 + self.g(6.0) {
                let share = ((at.x - t0) / (t1 - t0)).clamp(0.0, 1.0) * self.most;
                return Some(Hit::Track(t, share));
            }
        }
        let (inner_left, inner_right) = (left + self.g(PAD), right - self.g(PAD));
        if at.x < inner_left || at.x > inner_right {
            return None;
        }
        for (side, top) in [(true, tiles.fields[0]), (false, tiles.fields[1])] {
            let Some(top) = top else {
                continue;
            };
            let field = top + (FIELD_ROW - FIELD) / 2.0;
            if at.y >= down(field) && at.y <= down(field + FIELD) {
                return Some(Hit::Field(side));
            }
        }
        None
    }

    /// The menu of `side`'s devices on the panel whose top left is `p0`,
    /// as far as it has grown out of its field.
    fn menu_rect(
        &self,
        tiles: &Tiles,
        a: &Audio,
        side: bool,
        p0: Point,
        grown: f32,
    ) -> Option<[Point; 2]> {
        let (top, h) = tiles.menu(a, side)?;
        let field = tiles.fields[usize::from(!side)]? + (FIELD_ROW - FIELD) / 2.0;
        let (x0, x1) = (
            p0.x + self.g(INSET + PAD),
            p0.x + self.g(WIDTH - INSET - PAD),
        );
        let wider = self.g(4.0) * grown;
        let mix = |a: f32, b: f32| p0.y + self.g(a + (b - a) * grown);
        Some([
            Point::new(x0 - wider, mix(field, top)),
            Point::new(x1 + wider, mix(field + FIELD, top + h)),
        ])
    }

    /// The device of `side`'s menu under `at`, once the menu is all but
    /// open, so that a second click on a field never picks one.
    fn on_menu(&self, a: &Audio, tiles: &Tiles, side: bool, at: Point, p0: Point) -> Option<Hit> {
        let (_, shown) = self.unrolled()?;
        let [m0, m1] = self.menu_rect(tiles, a, side, p0, 1.0)?;
        if shown < 0.9 || at.x < m0.x || at.x > m1.x || at.y < m0.y || at.y > m1.y {
            return None;
        }
        let i = ((at.y - m0.y - self.g(LIST_PAD)) / self.g(OPTION)).floor();
        (i >= 0.0 && (i as usize) < a.side(side).0.len()).then_some(Hit::Choice(side, i as usize))
    }

    /// Along the bar, what the microphone takes before the speaker while
    /// an app hears it: nothing down a side, where it doesn't show.
    fn mic_length(&self, faces: &[InUse]) -> f32 {
        let recording = faces.iter().filter(|f| f.doing != Use::Plays).count();
        if recording == 0 || self.orientation != Orientation::Horizontal {
            return 0.0;
        }
        let (before, after) = self.stack_reach(recording);
        before + (self.side + MIC_ROOM) * self.k + after
    }

    /// Along the bar, how far the stack of `apps` on the speaker's or the
    /// microphone's corner reaches past it, before it and after it.
    fn stack_reach(&self, apps: usize) -> (f32, f32) {
        if apps == 0 {
            return (0.0, 0.0);
        }
        let (before, after) = self.reach[apps.min(MOST_BADGES) - 1];
        (before * self.k, after * self.k)
    }

    /// The apps in `faces` doing what `doing` keeps, as many as show.
    fn stack(faces: &[InUse], doing: impl Fn(Use) -> bool) -> Vec<&InUse> {
        faces
            .iter()
            .filter(|f| doing(f.doing))
            .take(MOST_BADGES)
            .collect()
    }

    /// The apps of `stack` on the corner of the speaker or the microphone
    /// whose middle is `c` and whose box is `side` square. Each is its own
    /// icon, or its first letter on a disc of a colour from its name where
    /// the theme has no icon.
    fn draw_stack(&self, scene: &mut Scene, pen: &mut Pen, stack: &[&InUse], c: Point, side: f32) {
        let px = (icon_badge::size(&pen.icons, side) * pen.scale).round() as u32;
        let badges = (stack.iter())
            .map(|f| match icons::icon(&f.icon, px) {
                Icon::Ready(pixmap) => (Inside::Bitmap(pixmap), pen.theme.surface),
                Icon::Coming => (Inside::Coming, pen.theme.surface),
                Icon::Missing => {
                    let letter = f.app.chars().next().unwrap_or(' ');
                    (Inside::Letter(letter), icon_badge::hue(&f.app))
                }
            })
            .collect();
        icon_badge::stack(scene, pen, c, side, self.orientation, badges);
    }

    /// The picture of the output `d`, or the input, as the bar and the
    /// panel show it.
    fn symbol(d: Option<&Device>, output: bool) -> Symbol {
        match (d, output) {
            (Some(d), false) if d.muted => Symbol::MicMuted,
            (_, false) => Symbol::Mic,
            (Some(d), true) => Symbol::speaker(d.volume, d.muted),
            (None, true) => Symbol::Speaker(2),
        }
    }

    /// The output's picture on the bar, and its colour: the alert's while
    /// it is muted, whatever the icons' colour is, and the colour at rest
    /// faded while there is none.
    fn speaker(d: Option<&Device>, pen: &Pen) -> (Symbol, Rgba) {
        let rest = pen.icons.rest(pen.theme);
        let color = match d {
            Some(d) if d.muted => pen.theme.alert,
            Some(_) => rest,
            None => rest.faded(0.5),
        };
        (Self::symbol(d, true), color)
    }

    fn kind_symbol(kind: Kind) -> Symbol {
        match kind {
            Kind::Speaker => Symbol::Speaker(2),
            Kind::Headphones => Symbol::Headphones,
            Kind::Display => Symbol::Display,
            Kind::Mic => Symbol::Mic,
        }
    }

    fn draw_card(
        &self,
        scene: &mut Scene,
        rect @ [p0, _]: [Point; 2],
        fade: f32,
        pointer: Option<Point>,
        pen: &mut Pen,
    ) {
        let audio = pulse::audio();
        let mut s = Sheet::new(scene, pen, p0, self.size, fade).wide(WIDTH);
        let (left, right) = (s.left(), s.right());
        let (face, big) = (Family::Sans.into(), s.g(sheet::PAIR_BIG));
        let a = match &audio {
            Some(Ok(a)) => a.clone(),
            other => {
                // The log has pactl's own words.
                let why = match other {
                    Some(Err(e)) if e.starts_with("cannot run pactl") => "pactl is missing",
                    Some(Err(_)) => "No sound server",
                    _ => "Listening for the sound server…",
                };
                s.band((Symbol::Speaker(2), "Sound", Some(why)), &[], face, big);
                return;
            }
        };
        let output = a.device(true);
        let subtitle = output.map_or("No output", |d| d.label.as_str());
        let theme = s.pen.theme;
        let figures = figures(&a, self.input);
        let pair: Vec<sheet::PairFigure> = (figures.iter())
            .zip([("Output", theme.primary), ("Input", theme.secondary)])
            .map(|((figure, under), (name, color))| (name, figure.as_str(), under.as_str(), color))
            .collect();
        let title = (Self::symbol(output, true), "Sound", Some(subtitle));
        s.band(title, &pair, face, big);

        let lit = pointer.and_then(|at| self.hit(&a, at, p0));
        let tiles = Tiles::of(&a, self);
        s.tile(left, right, tiles.volume.0, tiles.volume.1);
        if let Some((top, bottom)) = tiles.apps {
            s.tile(left, right, top, bottom);
            let playing = match a.streams.len() {
                0 => String::new(),
                1 => "1 playing".into(),
                n => format!("{n} playing"),
            };
            s.tile_title(left, right, top, "Apps", &playing);
            if a.streams.is_empty() {
                let size = s.g(10.5);
                let middle = s.p0.y + s.g(top + TITLE + VOLUME / 2.0);
                let at = Point::new(left + s.g(PAD), middle - s.pen.capitals(0.0, size));
                let ink = s.ink(0.4);
                s.pen
                    .write(s.scene, "Nothing is playing", at, Align::Start, size, ink);
            }
        }
        for (t, middle) in tiles.levels(&a) {
            self.draw_level(&mut s, &a, t, middle, lit);
        }
        let (top, bottom) = tiles.devices;
        s.tile(left, right, top, bottom);
        s.tile_title(left, right, top, "Devices", "");
        for (side, top) in [(true, tiles.fields[0]), (false, tiles.fields[1])] {
            if let Some(top) = top {
                self.draw_field(&mut s, &a, side, top, lit);
            }
        }
        if let Some((side, shown)) = self.unrolled() {
            self.draw_menu(&mut s, rect, &a, &tiles, side, ease(shown), lit);
        }
    }

    /// The field of the output in use, or of the input, its row's top
    /// `top` down at the shipped size: the device's picture, what it is,
    /// its name, and the chevron that turns as its list unrolls.
    fn draw_field(&self, s: &mut Sheet, a: &Audio, side: bool, top: f32, lit: Option<Hit>) {
        let theme = s.pen.theme;
        let accent = if side { theme.primary } else { theme.secondary };
        let (x0, x1) = (s.left() + s.g(PAD), s.right() - s.g(PAD));
        let y0 = s.p0.y + s.g(top + (FIELD_ROW - FIELD) / 2.0);
        let y1 = y0 + s.g(FIELD);
        let middle = (y0 + y1) / 2.0;
        let open = self
            .unrolled()
            .filter(|(o, _)| *o == side)
            .map_or(0.0, |(_, v)| v);
        let hovered = lit == Some(Hit::Field(side));
        let box_ = RoundedRect {
            p0: Point::new(x0, y0),
            p1: Point::new(x1, y1),
            radii: [s.g(11.0); 4],
            color: s.ink(if hovered { 0.075 } else { 0.05 }),
        };
        s.scene.push(box_);
        // The accent comes in as the list unrolls.
        if open > 0.0 {
            s.scene.push(RoundedRect {
                color: accent.faded(0.1 * open * s.fade),
                ..box_
            });
        }
        let edge = s.ink(0.08).mix(s.faded(accent.alpha(0.6)), open);
        s.scene.push(
            RoundedRect {
                color: edge,
                ..box_
            }
            .outline(1.0, edge),
        );
        let d = a.device(side);
        let symbol = d.map_or(Self::symbol(None, side), |d| Self::kind_symbol(d.kind));
        let ink = s.ink(0.75).mix(s.faded(accent), 0.4 + 0.6 * open);
        let c = Point::new(x0 + s.g(21.0), middle);
        s.pen.icon(s.scene, symbol, c, s.g(17.0), ink);
        let x = x0 + s.g(40.0);
        let room = x1 - s.g(34.0) - x;
        let small = s.g(8.5);
        let caption = if side { "OUTPUT" } else { "INPUT" };
        let ink = s.ink(0.42);
        let at = Point::new(x, middle - s.g(6.5));
        s.pen.write(s.scene, caption, at, Align::Start, small, ink);
        let size = s.g(11.5);
        let none = if side { "No outputs" } else { "No inputs" };
        let name = d.map_or(none, |d| d.label.as_str());
        let name = s.pen.fit_in(Family::Sans, name, room, size);
        let ink = s.ink(0.92);
        let at = Point::new(x, middle + s.g(7.5));
        s.pen.write(s.scene, &name, at, Align::Start, size, ink);
        let ink = s.ink(0.5).mix(s.faded(accent), open);
        let c = Point::new(x1 - s.g(17.0), middle);
        s.pen
            .icon(s.scene, Symbol::ChevronsUpDown, c, s.g(14.0), ink);
    }

    /// The row of `t`'s volume, its middle `middle` down at the shipped
    /// size: the button that mutes it, with its picture or its app's icon,
    /// what it is over its track, and its volume at the row's right.
    fn draw_level(&self, s: &mut Sheet, a: &Audio, t: Target, middle: f32, lit: Option<Hit>) {
        let Some((share, muted)) = a.level(t) else {
            return;
        };
        let middle = s.p0.y + s.g(middle);
        let left = s.left() + s.g(PAD);
        let theme = s.pen.theme;
        let color = match t {
            Target::Input => theme.secondary,
            Target::Output | Target::Stream(_) => theme.primary,
        };
        let side = s.g(26.0);
        let c = Point::new(left + side / 2.0, middle);
        let shade = if lit == Some(Hit::Mute(t)) { 0.1 } else { 0.05 };
        s.scene.push(RoundedRect {
            p0: Point::new(c.x - side / 2.0, c.y - side / 2.0),
            p1: Point::new(c.x + side / 2.0, c.y + side / 2.0),
            radii: [s.g(8.0); 4],
            color: s.ink(shade),
        });
        let (name, detail) = match t {
            Target::Output | Target::Input => {
                let output = t == Target::Output;
                let d = a.device(output);
                let ink = s.faded(if muted { theme.alert } else { color });
                let symbol = Self::symbol(d, output);
                s.pen.icon(s.scene, symbol, c, s.g(16.0), ink);
                let name = if output { "Output" } else { "Input" };
                (
                    name.to_owned(),
                    d.map_or(String::new(), |d| d.label.clone()),
                )
            }
            Target::Stream(i) => {
                let Some(st) = a.streams.iter().find(|st| st.index == i) else {
                    return;
                };
                Self::draw_app_icon(s, &st.icon, &st.app, c, muted);
                (st.app.clone(), st.title.clone())
            }
        };

        let (t0, t1) = self.track(s.p0, t);
        // The name over the track, and the device or what plays after it,
        // fainter.
        let small = s.g(9.5);
        let y = middle - s.g(5.0);
        let name = s.pen.fit_in(Family::Sans, &name, t1 - t0, small);
        let ink = s.ink(0.75);
        let at = Point::new(t0, y);
        s.pen.write(s.scene, &name, at, Align::Start, small, ink);
        let after = t0 + s.pen.width(&name, small) + s.g(5.0);
        if !detail.is_empty() && after < t1 - s.g(20.0) {
            let detail = format!("· {detail}");
            let detail = s.pen.fit_in(Family::Sans, &detail, t1 - after, small);
            let ink = s.ink(0.4);
            let at = Point::new(after, y);
            s.pen.write(s.scene, &detail, at, Align::Start, small, ink);
        }
        // The track in the slider's look the settings chose, as theirs
        // are, in the input's colour for the input, and grey while muted.
        let y = middle + s.g(6.0);
        let along = (share / self.most).clamp(0.0, 1.0);
        let held = self.held.get() == Some(t);
        let hover = matches!(lit, Some(Hit::Track(o, _)) if o == t);
        let mut tinted = theme.clone();
        tinted.primary = if muted {
            theme.on_surface.alpha(0.35)
        } else {
            color
        };
        let ink = crate::looks::Ink::new(&tinted, s.fade);
        let at = Point::new(t0, y - crate::looks::SLIDER / 2.0);
        let look = s.pen.controls.slider;
        crate::looks::slider(s.scene, look, at, t1 - t0, along, hover, held, ink);
        let size = s.g(12.0);
        let figure = if muted {
            "muted".to_owned()
        } else {
            volume(share)
        };
        let lift = s.pen.capitals(0.0, size);
        let at = Point::new(s.p0.x + s.g(figure_end(t)), middle - lift);
        let ink = if muted {
            s.faded(theme.alert)
        } else {
            s.ink(0.9)
        };
        s.pen.write(s.scene, &figure, at, Align::End, size, ink);
        if t == Target::Output
            && let Some(d) = a.device(true)
        {
            let (x0, x1) = ceiling_button();
            let at = Point::new(s.p0.x + s.g(x0), middle - crate::looks::CHOICE / 2.0);
            let width = s.g(x1 - x0);
            let (word, _) = ceiling_offer(d);
            let ink = crate::looks::Ink::new(s.pen.theme, s.fade);
            let look = s.pen.controls.choice;
            let lit = lit == Some(Hit::Ceiling);
            crate::looks::button(s.scene, s.pen, look, at, width, word, lit, ink);
        }
    }

    /// An app's icon from the theme, dimmed while it is muted, or the
    /// first letter of its name on a tile where the theme has none.
    fn draw_app_icon(s: &mut Sheet, icon: &str, app: &str, c: Point, muted: bool) {
        let side = s.g(18.0);
        let px = (side * s.pen.scale).round() as u32;
        let opacity = if muted { 0.35 } else { 1.0 } * s.fade;
        match icons::icon(icon, px) {
            Icon::Ready(pixmap) => {
                let at = Point::new(c.x - side / 2.0, c.y - side / 2.0);
                let scale = s.pen.scale;
                s.scene.push(Bitmap::new(pixmap, at, scale, opacity));
            }
            Icon::Coming => {}
            Icon::Missing => {
                let accent = s.pen.theme.primary;
                s.scene.push(RoundedRect {
                    p0: Point::new(c.x - side / 2.0, c.y - side / 2.0),
                    p1: Point::new(c.x + side / 2.0, c.y + side / 2.0),
                    radii: [s.g(5.0); 4],
                    color: accent.faded(0.25 * opacity),
                });
                let letter: String = app.chars().take(1).flat_map(char::to_uppercase).collect();
                let size = s.g(11.0);
                let ink = accent.faded(opacity);
                s.pen.text(s.scene, &letter, c, size, ink);
            }
        }
    }

    /// The menu of `side`'s devices, grown out of its field as far as
    /// `grown`, over the rest of the panel `panel`, which dims under it:
    /// every device, a check by the one in use, and the one under the
    /// pointer lit.
    #[allow(clippy::too_many_arguments)]
    fn draw_menu(
        &self,
        s: &mut Sheet,
        panel: [Point; 2],
        a: &Audio,
        tiles: &Tiles,
        side: bool,
        grown: f32,
        lit: Option<Hit>,
    ) {
        let Some(rect) = self.menu_rect(tiles, a, side, s.p0, grown) else {
            return;
        };
        let Some([full0, _]) = self.menu_rect(tiles, a, side, s.p0, 1.0) else {
            return;
        };
        let theme = s.pen.theme;
        let accent = if side { theme.primary } else { theme.secondary };
        // The rest of the panel steps back.
        let (l, r) = (s.left(), s.right());
        s.scene.push(RoundedRect {
            p0: Point::new(l - s.g(4.0), s.p0.y + s.g(BAND - 4.0)),
            p1: Point::new(r + s.g(4.0), s.p0.y + s.g(tiles.bottom() + 4.0)),
            radii: [s.g(12.0); 4],
            color: theme.surface.alpha(0.6 * grown * s.fade),
        });
        let radius = s.g(12.0);
        let shadow = s.pen.shadow.faded(grown * s.fade);
        sheet::shadow(s.scene, rect, radius, &shadow, panel);
        let card = RoundedRect {
            p0: rect[0],
            p1: rect[1],
            radii: [radius; 4],
            color: theme.surface.faded(s.fade),
        };
        s.scene.push(card);
        s.scene.push(RoundedRect {
            color: s.ink(0.05).mix(accent.faded(0.07 * s.fade), 0.5),
            ..card
        });
        let edge = s.ink(0.1).mix(s.faded(accent.alpha(0.5)), 0.4);
        s.scene.push(
            RoundedRect {
                color: edge,
                ..card
            }
            .outline(1.0, edge),
        );

        let before = s.scene.set_window(Some(Window::new(rect)));
        let fade = s.fade;
        s.fade = fade * grown.powf(1.5);
        let (x0, x1) = (rect[0].x, rect[1].x);
        let (devices, chosen) = a.side(side);
        for (i, d) in devices.iter().enumerate() {
            let row = full0.y + s.g(LIST_PAD + i as f32 * OPTION);
            let middle = row + s.g(OPTION / 2.0);
            let on = d.name == chosen;
            if lit == Some(Hit::Choice(side, i)) {
                s.scene.push(RoundedRect {
                    p0: Point::new(x0 + s.g(5.0), row + s.g(1.0)),
                    p1: Point::new(x1 - s.g(5.0), row + s.g(OPTION - 1.0)),
                    radii: [s.g(8.0); 4],
                    color: accent.faded(0.16 * s.fade),
                });
            }
            let ink = if on { s.faded(accent) } else { s.ink(0.55) };
            let c = Point::new(x0 + s.g(25.0), middle);
            let symbol = Self::kind_symbol(d.kind);
            s.pen.icon(s.scene, symbol, c, s.g(15.0), ink);
            let size = s.g(11.0);
            let x = x0 + s.g(44.0);
            let room = x1 - s.g(36.0) - x;
            let label = s.pen.fit_in(Family::Sans, &d.label, room, size);
            let at = Point::new(x, middle - s.pen.capitals(0.0, size));
            let ink = s.ink(if on { 0.95 } else { 0.75 });
            s.pen.write(s.scene, &label, at, Align::Start, size, ink);
            if on {
                let c = Point::new(x1 - s.g(21.0), middle);
                let ink = s.faded(accent);
                s.pen.icon(s.scene, Symbol::Check, c, s.g(14.0), ink);
            }
        }
        s.fade = fade;
        s.scene.set_window(before);
    }
}

/// Where the figure at the right of `t`'s volume row ends, across, at the
/// shipped size: the output's and the input's before the output's ceiling
/// button, so that the two still line up, and an app's at the panel's
/// right.
fn figure_end(t: Target) -> f32 {
    let end = WIDTH - INSET - PAD;
    match t {
        Target::Output | Target::Input => end - CEILING.0 - CEILING.1,
        Target::Stream(_) => end,
    }
}

/// The output's ceiling button, across, at the shipped size.
fn ceiling_button() -> (f32, f32) {
    let end = WIDTH - INSET - PAD;
    (end - CEILING.0, end)
}

/// What the ceiling button says for output `d`, and the ceiling a press on
/// it sets, in per cent of the device's own full volume: its volume now,
/// which tonish then shows as 100 %; or under a ceiling, 100, its whole
/// range again. Reset writes 100 rather than taking the name out, which
/// `changes.luau` can't do for a name `config.luau` sets.
fn ceiling_offer(d: &Device) -> (&'static str, f32) {
    if pulse::ceiling(&d.name) < 1.0 {
        ("Reset", 100.0)
    } else {
        ("Set as 100%", pulse::own_percent(d))
    }
}

/// The band's figures, each with what says more under it: the output's
/// volume over the output's name, and with `input`, the input's over the
/// input's. A muted device's says so in place of its volume, which would
/// tell of a sound nobody hears.
fn figures(a: &Audio, input: bool) -> Vec<(String, String)> {
    let sides: &[bool] = if input { &[true, false] } else { &[true] };
    (sides.iter())
        .map(|&output| match a.device(output) {
            Some(d) if d.muted => ("Muted".to_owned(), d.label.clone()),
            Some(d) => (volume(d.volume), d.label.clone()),
            None => {
                let none = if output { "no output" } else { "no input" };
                ("–".to_owned(), none.to_owned())
            }
        })
        .collect()
}

impl Widget for Sound {
    fn name(&self) -> &'static str {
        NAME
    }

    /// The speaker's and the volume's, and the faces' before them while
    /// apps play or hear, which slides the widgets beside it along.
    fn length(&self) -> f32 {
        let faces = pulse::faces();
        let playing = faces.iter().filter(|f| f.doing == Use::Plays).count();
        let (before, after) = self.stack_reach(playing);
        self.length + self.mic_length(&faces) + before + after
    }

    fn draw(&self, scene: &mut Scene, center: Point, pen: &mut Pen) {
        let audio = pulse::audio().and_then(Result::ok);
        let d = audio.as_ref().and_then(|a| a.device(true));
        let side = self.side * self.k;
        let ink = pen.theme.on_surface;
        let rest = pen.icons.rest(pen.theme);
        let horizontal = self.orientation == Orientation::Horizontal;
        let faces = pulse::faces();
        let start = center.x - self.length() / 2.0 + ROOM * self.k;
        let recording = Self::stack(&faces, |u| u != Use::Plays);
        if horizontal && !recording.is_empty() {
            let (before, _) = self.stack_reach(recording.len());
            let m = Point::new(start + before + side / 2.0, center.y);
            // Live while any of them hears it.
            let (symbol, ink) = if recording.iter().any(|f| f.doing == Use::Hears) {
                (Symbol::Mic, Rgba::from_hex(HEARS, 1.0))
            } else {
                (Symbol::MicMuted, rest.faded(0.5))
            };
            pen.icon(scene, symbol, m, side, ink);
            self.draw_stack(scene, pen, &recording, m, side);
        }
        let playing = Self::stack(&faces, |u| u == Use::Plays);
        let (before, after) = self.stack_reach(playing.len());
        let c = if horizontal {
            let x = start + self.mic_length(&faces) + before + side / 2.0;
            Point::new(x, center.y)
        } else {
            // After the room its apps take before it along the bar.
            let top = center.y - self.length() / 2.0 + ROOM * self.k;
            Point::new(center.x, top + before + side / 2.0)
        };
        let (symbol, color) = Self::speaker(d, pen);
        pen.icon(scene, symbol, c, side, color);
        self.draw_stack(scene, pen, &playing, c, side);
        if !horizontal || !self.percent {
            return;
        }
        let size = self.size * self.k;
        let text = d.map_or_else(|| "–".to_owned(), |d| volume(d.volume));
        let x = c.x + side / 2.0 + after + GAP * self.k;
        let at = Point::new(x, center.y - pen.capitals(0.0, size));
        let color = if d.is_some_and(|d| d.muted) {
            pen.theme.alert
        } else {
            ink
        };
        pen.write(scene, &text, at, Align::Start, size, color);
    }

    /// The output's volume and the input's, or that one is muted.
    fn show(&self, _now: &Zoned) -> String {
        let Some(Ok(a)) = pulse::audio() else {
            return "no sound".into();
        };
        let figure = |t: Target| match a.level(t) {
            None => "none".to_owned(),
            Some((_, true)) => "muted".into(),
            Some((v, false)) => volume(v),
        };
        format!(
            "output {} input {}",
            figure(Target::Output),
            figure(Target::Input)
        )
    }

    /// Where the other panels with two figures have it, grown as the panel
    /// is.
    fn panel_button(&self) -> (f32, f32) {
        let (x, y) = sheet::PAIR_BUTTON;
        (self.g(x), self.g(y))
    }

    fn panel_size(&self) -> (f32, f32) {
        let height = match pulse::audio() {
            Some(Ok(a)) => Tiles::of(&a, self).bottom() + FOOT,
            _ => sheet::BAND_ALONE,
        };
        (self.g(WIDTH), self.g(height))
    }

    /// The output's volume, then the input's and what plays, told apart by
    /// their pictures and colours as on the panel: a device's name is as
    /// long as its maker likes.
    fn facts(&self, _now: &Zoned) -> Option<super::Facts> {
        use super::hover::{Mark, Tone};
        let Some(Ok(a)) = pulse::audio() else {
            return None;
        };
        let level = |output: bool, tone: Tone| {
            let d = a.device(output);
            let mark = Mark::Symbol(Self::symbol(d, output));
            match d {
                Some(d) if d.muted => (mark, Tone::Alert, "muted".to_owned()),
                Some(d) => (mark, tone, volume(d.volume)),
                None => (mark, Tone::Faint, "none".to_owned()),
            }
        };
        let (mark, tone, value) = level(true, Tone::Accent);
        let mut h = super::Facts::lead(mark, tone, "Output", value);
        let (mark, tone, value) = level(false, Tone::Second);
        h = h.fact(mark, tone, "Input", value);
        for f in pulse::faces() {
            let (tone, doing) = match f.doing {
                Use::Hears => (Tone::Own(Rgba::from_hex(HEARS, 1.0)), "hears you"),
                Use::Muted => (Tone::Faint, "muted"),
                Use::Plays => (Tone::Accent, "plays"),
            };
            h = h.fact(Mark::Dot, tone, f.app, doing);
        }
        Some(h)
    }

    fn draw_panel(
        &self,
        scene: &mut Scene,
        rect @ [p0, _]: [Point; 2],
        fade: f32,
        pointer: Option<Point>,
        pen: &mut Pen,
    ) {
        if let (Some(t), Some(at)) = (self.held.get(), pointer) {
            let (t0, t1) = self.track(p0, t);
            let share = ((at.x - t0) / (t1 - t0)).clamp(0.0, 1.0) * self.most;
            pulse::set_volume(t, share);
        }
        if fade > 0.0 {
            self.draw_card(scene, rect, fade, pointer, pen);
        }
    }

    fn press_panel(&self, at: Point, [p0, _]: [Point; 2], button: engine::Button) -> Pressed {
        if button != engine::Button::Left {
            return Pressed::Nothing;
        }
        let Some(Ok(a)) = pulse::audio() else {
            return Pressed::Nothing;
        };
        match self.hit(&a, at, p0) {
            Some(Hit::Mute(t)) => pulse::toggle_mute(t),
            Some(Hit::Track(t, share)) => {
                self.held.set(Some(t));
                pulse::set_volume(t, share);
            }
            Some(Hit::Ceiling) => {
                let Some(d) = a.device(true) else {
                    return Pressed::Nothing;
                };
                let (_, percent) = ceiling_offer(d);
                info!(device = %d.name, percent, "sound ceiling set");
                let ceiling = BTreeMap::from([(d.name.clone(), percent)]);
                return Pressed::Change(vec![("sound.ceilings", Value::Map(ceiling))]);
            }
            Some(Hit::Field(side)) => self.toggle(side),
            Some(Hit::Away) => self.roll_up(),
            Some(Hit::Choice(side, i)) => {
                let (list, chosen) = a.side(side);
                if let Some(d) = list.get(i).filter(|d| d.name != chosen) {
                    pulse::choose(side, &d.name);
                }
                self.roll_up();
            }
            None => return Pressed::Nothing,
        }
        Pressed::Redraw
    }

    fn pressable(&self, at: Point, [p0, _]: [Point; 2]) -> bool {
        matches!(pulse::audio(), Some(Ok(a)) if self.hit(&a, at, p0).is_some())
    }

    fn release_panel(&self) {
        self.held.set(None);
    }

    fn panel_closed(&self) {
        self.held.set(None);
        self.dropdown.set(None);
    }

    /// The output's volume, a step a notch, up to the most the settings
    /// allow.
    fn scroll(&self, steps: f32) {
        pulse::step(Target::Output, -steps.signum() * self.step, self.most);
    }

    /// Over a volume's row, that volume, a step a notch, as on the bar;
    /// nothing while the devices' menu is open over the rows.
    fn scroll_panel(&self, at: Point, [p0, _]: [Point; 2], steps: f32) -> bool {
        let Some(Ok(a)) = pulse::audio() else {
            return false;
        };
        if self.unrolling().is_some() {
            return false;
        }
        let tiles = Tiles::of(&a, self);
        let (left, right) = (p0.x + self.g(INSET), p0.x + self.g(WIDTH - INSET));
        let row = (tiles.levels(&a).into_iter())
            .find(|&(_, middle)| (at.y - p0.y - self.g(middle)).abs() <= self.g(VOLUME / 2.0));
        match row {
            Some((t, _)) if at.x >= left && at.x <= right => {
                pulse::step(t, -steps.signum() * self.step, self.most);
                true
            }
            _ => false,
        }
    }

    /// For the rows and the buttons lit under the pointer, and the drag.
    fn follows_pointer(&self) -> bool {
        true
    }

    /// A frame at a time while a list unrolls or rolls up; otherwise the
    /// sound's thread nudges the shell as it changes.
    fn next_change(&self, _now: &Zoned) -> Option<Duration> {
        self.moving().then_some(Duration::from_millis(12))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::BadgeCorner;
    use crate::icons::symbols::{self, IconStyle, drawn};
    use crate::testing::with_pen;

    /// The sound on a bar along the top, with the shipped icons as `set`
    /// leaves them.
    fn with_icons(set: impl FnOnce(&mut Symbols)) -> Sound {
        on_a_bar(Orientation::Horizontal, set)
    }

    /// As [`with_icons`], on a bar of `orientation`.
    fn on_a_bar(orientation: Orientation, set: impl FnOnce(&mut Symbols)) -> Sound {
        let config = config::Config::default();
        let mut symbols = Symbols::from_config(&config);
        set(&mut symbols);
        let fit = Fit::new(orientation, config.bar.thickness);
        let size = config.font.size;
        with_pen(|pen| Sound::new(&config.sound, &symbols, size, fit, pen.fonts))
    }

    const CORNERS: [BadgeCorner; 4] = [
        BadgeCorner::TopLeft,
        BadgeCorner::TopRight,
        BadgeCorner::BottomLeft,
        BadgeCorner::BottomRight,
    ];

    fn top(corner: BadgeCorner) -> bool {
        matches!(corner, BadgeCorner::TopLeft | BadgeCorner::TopRight)
    }

    /// What `s` draws round `center` by a pen with the badges on `corner`,
    /// and the icons among it.
    fn on_bar(s: &Sound, center: Point, corner: BadgeCorner) -> (Scene, Vec<symbols::Drawn>) {
        drawn(|| {
            with_pen(|pen| {
                pen.icons.badge_corner = corner;
                let mut scene = Scene::new();
                s.draw(&mut scene, center, pen);
                scene
            })
        })
    }

    /// The sound on a bar along the top, its badges `share` of the speaker
    /// across.
    fn badged(share: f32) -> Sound {
        with_icons(|symbols| symbols.badge_size = share)
    }

    /// The sound's widget on a bar along the top, with the input on its
    /// panel or without it.
    fn sound(input: bool) -> Sound {
        let mut config = config::Config::default();
        config.sound.input = input;
        let symbols = Symbols::from_config(&config);
        let fit = Fit::new(Orientation::Horizontal, config.bar.thickness);
        let size = config.font.size;
        with_pen(|pen| Sound::new(&config.sound, &symbols, size, fit, pen.fonts))
    }

    fn figure(figure: &str, under: &str) -> (String, String) {
        (figure.to_owned(), under.to_owned())
    }

    /// Each over its device's name, the device in use's.
    #[test]
    fn the_sound_s_band_shows_the_output_s_and_the_input_s_volume() {
        let mut a = pulse::sample();
        let both = [figure("62%", "Speakers"), figure("80%", "Microphone")];
        assert_eq!(figures(&a, true), both);
        a.output = "headphones".into();
        a.inputs.clear();
        let other = [figure("40%", "Headphones"), figure("–", "no input")];
        assert_eq!(figures(&a, true), other);
    }

    #[test]
    fn a_muted_device_s_figure_says_muted() {
        let mut a = pulse::sample();
        a.outputs[0].muted = true;
        assert_eq!(figures(&a, true)[0], figure("Muted", "Speakers"));
        a.inputs[0].muted = true;
        assert_eq!(figures(&a, true)[1], figure("Muted", "Microphone"));
    }

    /// As the panel then shows no input at all.
    #[test]
    fn without_the_input_the_band_shows_the_output_alone() {
        assert_eq!(
            figures(&pulse::sample(), false),
            [figure("62%", "Speakers")]
        );
    }

    /// The band alone, with nothing under it, says why under its title:
    /// the log has pactl's own words.
    #[test]
    fn without_a_sound_server_the_band_says_why() {
        let w = sound(true);
        for (failed, why) in [
            (None, "Listening for the sound server…"),
            (
                Some("cannot run pactl: No such file or directory (os error 2)"),
                "pactl is missing",
            ),
            (
                Some("Connection failure: Connection refused"),
                "No sound server",
            ),
        ] {
            if let Some(e) = failed {
                pulse::failed(e);
            }
            sheet::assert_band_alone(&w, WIDTH, why);
        }
    }

    /// The sound leaves room along the bar for its apps' badges, and the
    /// last of them ends a tenth of the speaker's ink short of it.
    #[test]
    fn a_larger_badge_reaches_further_past_the_icon() {
        for apps in [1, 3] {
            let reach = |share| badged(share).stack_reach(apps).1;
            let (small, shipped, large) = (reach(0.3), reach(0.5), reach(0.7));
            assert!(0.0 < small && small < shipped && shipped < large, "{apps}");
        }
        let app = |name: &str| InUse {
            app: name.into(),
            icon: String::new(),
            doing: Use::Plays,
        };
        let apps = [app("mpv"), app("Firefox"), app("Zoom")];
        let stack: Vec<&InUse> = apps.iter().collect();
        for share in [0.3, 0.7] {
            let s = badged(share);
            let side = s.side * s.k;
            let scene = with_pen(|pen| {
                pen.icons.badge_size = share;
                let mut scene = Scene::new();
                s.draw_stack(&mut scene, pen, &stack, Point::new(0.0, 0.0), side);
                scene
            });
            let end = (scene.shapes.iter())
                .map(|s| s.bounds()[1].x)
                .fold(f32::MIN, f32::max);
            let room = side / 2.0 + s.stack_reach(stack.len()).1 - end;
            let after = 0.1 * side * symbols::INK;
            assert!((room - after).abs() < 1e-3, "{share}: {room} after");
        }
    }

    /// Two apps that hear the microphone, on every corner: the widget grows
    /// by what their badges reach on the corner's side alone, and they keep
    /// a tenth of the ink from what lies there: on the left, the room at the
    /// widget's start, and on the right, the room before the speaker.
    #[test]
    fn the_apps_stack_on_any_corner_and_the_widget_keeps_room_on_its_side() {
        let center = Point::new(300.0, 20.0);
        let corners = [
            BadgeCorner::TopLeft,
            BadgeCorner::TopRight,
            BadgeCorner::BottomLeft,
            BadgeCorner::BottomRight,
        ];
        for corner in corners {
            let s = with_icons(|symbols| symbols.badge_corner = corner);
            pulse::hearing(&[]);
            let alone = s.length();
            pulse::hearing(&["Zoom", "OBS"]);
            let (before, after) = s.stack_reach(2);
            let left = matches!(corner, BadgeCorner::TopLeft | BadgeCorner::BottomLeft);
            assert_eq!((before > 0.0, after > 0.0), (left, !left), "{corner:?}");
            let mic = (s.side + MIC_ROOM) * s.k;
            assert_eq!(s.length(), alone + mic + before + after, "{corner:?}");
            let (scene, icons) = drawn(|| {
                with_pen(|pen| {
                    pen.icons.badge_corner = corner;
                    let mut scene = Scene::new();
                    s.draw(&mut scene, center, pen);
                    scene
                })
            });
            let surface = with_pen(|pen| pen.theme.surface);
            let rings = (scene.shapes.iter()).filter(|shape| shape.color() == surface);
            let (start, end) = rings.fold((f32::MAX, f32::MIN), |(a, b), shape| {
                let [p0, p1] = shape.bounds();
                (a.min(p0.x), b.max(p1.x))
            });
            let [microphone, speaker] = icons[..] else {
                panic!("{corner:?}: {icons:?}");
            };
            assert_eq!(microphone.symbol, Symbol::Mic);
            let room = (ROOM + 0.1 * s.side * symbols::INK) * s.k;
            if left {
                let widget = center.x - s.length() / 2.0;
                assert!((start - widget - room).abs() < 1e-3, "{corner:?}: {start}");
            } else {
                let gap = speaker.center.x - speaker.side / 2.0 - end;
                let want = (MIC_ROOM + 0.1 * s.side * symbols::INK) * s.k;
                assert!((gap - want).abs() < 1e-3, "{corner:?}: {gap}");
            }
        }
    }

    /// Two apps that play, on every corner, each a letter on a disc of its
    /// own colour: the first lies on the speaker's corner and the second a
    /// peek further along the bar, down from a bottom corner and up from a
    /// top one, and neither to the side.
    #[test]
    fn down_a_side_the_apps_fan_along_the_bar_and_the_speaker_stays_in_its_middle() {
        let center = Point::new(20.0, 300.0);
        pulse::playing(&["mpv", "Firefox"]);
        for corner in CORNERS {
            let s = on_a_bar(Orientation::Vertical, |symbols| {
                symbols.badge_corner = corner;
            });
            let (scene, icons) = on_bar(&s, center, corner);
            let [speaker] = icons[..] else {
                panic!("{corner:?}: {icons:?}");
            };
            assert_eq!(speaker.center.x, center.x, "{corner:?}");
            let disc = |app: &str| {
                let color = icon_badge::hue(app);
                let disc = scene.shapes.iter().find(|shape| shape.color() == color);
                let [p0, p1] = disc.unwrap_or_else(|| panic!("{corner:?}: {app}")).bounds();
                Point::new((p0.x + p1.x) / 2.0, (p0.y + p1.y) / 2.0)
            };
            let (first, second) = (disc("mpv"), disc("Firefox"));
            let at = icon_badge::corner(speaker.center, speaker.side, corner);
            let off = (first.x - at.x).hypot(first.y - at.y);
            assert!(off < 1e-3, "{corner:?}: the first off by {off}");
            assert!((second.x - at.x).abs() < 1e-3, "{corner:?}");
            let away = second.y - first.y;
            assert!(
                if top(corner) { away < 0.0 } else { away > 0.0 },
                "{corner:?}"
            );
        }
    }

    /// The widget grows by what two apps' badges reach along the bar, on
    /// the corner's side alone, and they keep the room at the widget's end
    /// and a tenth of the ink from its end on that side.
    #[test]
    fn down_a_side_the_widget_is_as_long_as_its_apps_reach() {
        let center = Point::new(20.0, 300.0);
        for corner in CORNERS {
            let s = on_a_bar(Orientation::Vertical, |symbols| {
                symbols.badge_corner = corner;
            });
            pulse::playing(&[]);
            let alone = s.length();
            pulse::playing(&["mpv", "Firefox"]);
            let (before, after) = s.stack_reach(2);
            let top = top(corner);
            assert_eq!((before > 0.0, after > 0.0), (top, !top), "{corner:?}");
            assert_eq!(s.length(), alone + before + after, "{corner:?}");
            let (scene, _) = on_bar(&s, center, corner);
            let surface = with_pen(|pen| pen.theme.surface);
            let rings = (scene.shapes.iter()).filter(|shape| shape.color() == surface);
            let (start, end) = rings.fold((f32::MAX, f32::MIN), |(a, b), shape| {
                let [p0, p1] = shape.bounds();
                (a.min(p0.y), b.max(p1.y))
            });
            let room = (ROOM + 0.1 * s.side * symbols::INK) * s.k;
            let half = s.length() / 2.0;
            let gap = if top {
                start - (center.y - half)
            } else {
                center.y + half - end
            };
            assert!((gap - room).abs() < 1e-3, "{corner:?}: {gap}");
        }
    }

    // ── The ceiling ──────────────────────────────────────────────────────────

    /// The panel's top left.
    const P0: Point = Point { x: 0.0, y: 0.0 };

    /// The middle of the output's ceiling button on `w`'s panel, with the
    /// sound as the reader has it.
    fn ceiling_at(w: &Sound) -> Point {
        let a = pulse::audio().unwrap().unwrap();
        let (_, middle) = Tiles::of(&a, w).levels(&a)[0];
        let (x0, x1) = ceiling_button();
        Point::new(w.g((x0 + x1) / 2.0), w.g(middle))
    }

    /// The change a press at `at` on `w`'s panel makes to the settings.
    fn pressed(w: &Sound, at: Point) -> Pressed {
        let rect = [P0, Point::new(w.g(WIDTH), 600.0)];
        w.press_panel(at, rect, engine::Button::Left)
    }

    fn ceiling_of(name: &str, percent: f32) -> Pressed {
        let ceiling = BTreeMap::from([(name.to_owned(), percent)]);
        Pressed::Change(vec![("sound.ceilings", Value::Map(ceiling))])
    }

    /// The speakers at 62 % of their own: their ceiling becomes 62, and
    /// the button says Set as 100% until it is.
    #[test]
    fn set_as_100_sets_the_output_s_ceiling_to_its_volume_now() {
        pulse::stand_in((0.62, false), (0.8, false));
        let w = sound(true);
        let at = ceiling_at(&w);
        assert!(w.pressable(at, [P0, P0]));
        assert_eq!(pressed(&w, at), ceiling_of("speakers", 62.0));
        let a = pulse::audio().unwrap().unwrap();
        assert_eq!(ceiling_offer(a.device(true).unwrap()).0, "Set as 100%");
        assert_eq!(pulse::level(Target::Output), Some((0.62, false)));
    }

    /// Under a ceiling of 40, the button says Reset, and a press sets the
    /// ceiling to 100, the speakers' whole range, at the volume they have.
    #[test]
    fn reset_gives_the_output_its_full_range_back() {
        pulse::stand_in((0.3, false), (0.8, false));
        pulse::ceilings(&BTreeMap::from([("speakers".to_owned(), 40.0)]));
        let w = sound(true);
        let a = pulse::audio().unwrap().unwrap();
        assert_eq!(ceiling_offer(a.device(true).unwrap()).0, "Reset");
        assert_eq!(pressed(&w, ceiling_at(&w)), ceiling_of("speakers", 100.0));
        pulse::ceilings(&BTreeMap::from([("speakers".to_owned(), 100.0)]));
        let a = pulse::audio().unwrap().unwrap();
        let d = a.device(true).unwrap();
        assert_eq!(ceiling_offer(d), ("Set as 100%", 30.0));
    }

    /// The output's and the input's, before the output's button and its
    /// figure, so that the two still line up; an app's runs on to the
    /// panel's end, where it has no button.
    #[test]
    fn the_two_tracks_end_together_beside_the_button() {
        let w = sound(true);
        let (_, output) = w.track(P0, Target::Output);
        let (_, input) = w.track(P0, Target::Input);
        let (_, app) = w.track(P0, Target::Stream(7));
        let (button, _) = ceiling_button();
        assert_eq!(output, input);
        assert!(output + w.g(FIGURE) <= w.g(button), "{output}");
        assert!(app > w.g(button), "{app}");
    }

    /// Whatever the icons' colour and style: only Glow's halo takes the
    /// accent, under the speaker's alert.
    #[test]
    fn a_muted_speaker_keeps_the_alert_colour_in_every_style() {
        let muted = Device {
            name: "speakers".into(),
            index: 1,
            label: "Speakers".into(),
            volume: 0.6,
            muted: true,
            kind: Kind::Speaker,
        };
        for style in IconStyle::ALL {
            with_pen(|pen| {
                (pen.icons.style, pen.icons.color) = (style, "second".into());
                let (symbol, color) = Sound::speaker(Some(&muted), pen);
                assert_eq!((symbol, color), (Symbol::Muted, pen.theme.alert));
                let (scene, _) = drawn(|| {
                    let mut scene = Scene::new();
                    pen.icon(&mut scene, symbol, Point::new(20.0, 20.0), 16.0, color);
                    scene
                });
                let line = scene.shapes.last().and_then(|s| s.pixels()).unwrap();
                let alert = [color.r, color.g, color.b];
                let mut inked = line.rgba.as_chunks::<4>().0.iter().filter(|p| p[3] > 0);
                assert!(inked.clone().count() > 0, "{style:?}");
                assert!(inked.all(|p| p[..3] == alert), "{style:?}");
            });
        }
    }

    /// However soft and far the shadow, and whichever way it falls, the
    /// open device menu's stays on the panel.
    #[test]
    fn the_device_menu_s_shadow_stays_on_the_panel() {
        pulse::stand_in((0.62, false), (0.8, false));
        let w = sound(true);
        w.dropdown.set(Some((true, Instant::now() - UNROLL, true)));
        let (width, height) = w.panel_size();
        let rect = [
            Point::new(60.0, 60.0),
            Point::new(60.0 + width, 60.0 + height),
        ];
        for direction in [0.0, 90.0, 180.0, 270.0] {
            let mut scene = Scene::new();
            with_pen(|pen| {
                pen.shadow = config::Shadow {
                    softness: 32.0,
                    distance: 16.0,
                    direction,
                    ..pen.shadow
                };
                w.draw_panel(&mut scene, rect, 1.0, None, pen);
            });
            scene.shapes.retain(|s| s.soft() > 0.0);
            assert_eq!(scene.shapes.len(), 1, "{direction}");
            let spilled = crate::testing::spilled(&scene, rect);
            assert_eq!(spilled, None, "{direction}");
        }
    }
}
