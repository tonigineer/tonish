//! The NZXT modes' presets in the settings, one mode's at a time: a switch
//! over them picks the mode and marks the one that runs, and under it are
//! the pump's and the fan's curves, what the Kraken's screen shows and the
//! RGB Controller's lighting. The rows are the NZXT part's, in
//! [`crate::settings::widgets::nzxt`], a set for each mode, of which the
//! modes not picked are left out as a row that doesn't apply is, so that
//! the search, the arrows and the command line treat each as any other
//! setting. The controls no other setting has are blocks here, laid out
//! once for both drawing them and finding what a press is on.

pub(super) mod curve;
#[cfg(test)]
mod tests;

use std::time::Instant;

use renderer::{Bitmap, Circle, Point, Rgba, RoundedRect, Shape};

use super::draw::Card;
use super::layout::{Placed, contains, rect};
use super::{Metrics, Response, SEGMENT, Settings};
use crate::changes::Value;
use crate::chooser::{self, Choose};
use crate::config::{
    Config, MOST_PICTURES, NzxtCurves, NzxtEffect, NzxtMode, NzxtPreset, NzxtScreen, NzxtSettings,
    NzxtShows, NzxtSource, PUMP_LEAST, color_text,
};
use crate::fonts::Family;
use crate::icons::symbols::Symbol;
use crate::looks;
use crate::settings::mixer::Hsv;
use crate::widgets::Align;
use crate::widgets::nzxt::{self as devices, Thumbnail};
use curve::{Drawn, Editor};

/// The screen's pictures, which the + after them adds to and a picture's ×
/// takes from.
pub(super) const PICTURES: &str = "nzxt.pictures";

/// Setting `$rest` of mode `$mode`'s preset, as a change names it: a
/// `&'static str` for each mode, which [`Response::Change`] takes.
macro_rules! path {
    ($mode:expr, $rest:literal) => {
        match $mode {
            NzxtMode::Quiet => concat!("nzxt.quiet.", $rest),
            NzxtMode::Normal => concat!("nzxt.normal.", $rest),
            NzxtMode::Full => concat!("nzxt.full.", $rest),
        }
    };
}

/// The switch's segments, wide enough to keep the mark under the running
/// one on one line; the room the curve's frame keeps at its left for the
/// duties' labels, its height, and the room under it for the
/// temperatures'; a picture's cell, and the room between two; the radius
/// of the × that takes a picture off, and how far its middle lies in from
/// its cell's corner; a GIF's preview, and the room between it and its
/// cell; how many of the effects' chips a line holds, which the colours
/// line up under; and a colour's round, the rounds' spacing, a swatch's
/// radius, the hue strip's thickness and how many pieces it is drawn in.
/// Controls, which keep their own size as the font grows.
const MODE_W: f32 = 116.0;
const CURVE_LEFT: f32 = 40.0;
const CURVE_H: f32 = 150.0;
const CURVE_UNDER: f32 = 26.0;
const CELL: f32 = 64.0;
const CELL_GAP: f32 = 8.0;
const X_R: f32 = 9.0;
const X_IN: f32 = 3.0;
const PREVIEW: f32 = 160.0;
const PREVIEW_GAP: f32 = 12.0;
const CHIPS: usize = 5;
const ROUND: f32 = 9.0;
const ROUNDS: f32 = 24.0;
const SWATCH_R: f32 = 7.5;
const STRIP: f32 = 10.0;
const HUES: usize = 36;
/// Down from the middle of the colours' first line: the swatches' line,
/// and the hue strip's.
const SWATCHES: f32 = 26.0;
const HUE_STRIP: f32 = 46.0;

/// The pump's and the fan's channel of the Kraken.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Channel {
    Pump,
    Fan,
}

impl Channel {
    fn curves(self, p: &NzxtPreset) -> &NzxtCurves {
        match self {
            Channel::Pump => &p.pump,
            Channel::Fan => &p.fan,
        }
    }

    /// The duty it never goes under, which the Kraken holds the pump to.
    fn least(self) -> f32 {
        match self {
            Channel::Pump => PUMP_LEAST,
            Channel::Fan => 0.0,
        }
    }
}

/// A preset's control that no other setting has, of the mode's preset it
/// names.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Block {
    /// Whose preset the part shows, a segment for each mode, which sets
    /// nothing.
    Modes,
    /// A channel's curve on one source, which its row shows while the
    /// channel follows it.
    Curve(NzxtMode, Channel, NzxtSource),
    /// What the screen shows: a [`Cell`] each for the liquid, black and
    /// every one of `nzxt.pictures`, and the + after them.
    Shows(NzxtMode),
    /// The lighting's effect, its chips on two lines.
    Effect(NzxtMode),
    /// The lighting's colours, the palette's swatches and the hue strip.
    Colours(NzxtMode),
}

impl Block {
    /// The settings its arrow drops beside its row's own: a picture shown
    /// goes with what is shown.
    pub(super) fn also(self) -> Option<&'static str> {
        match self {
            Block::Shows(mode) => Some(path!(mode, "screen.picture")),
            _ => None,
        }
    }
}

/// What a press on a block is on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Hit {
    Mode(NzxtMode),
    /// The editor of the curve of the row by this path.
    Curve(&'static str, curve::Hit),
    Cell(NzxtMode, Cell),
    /// The × of picture `usize` of `nzxt.pictures`, which takes it off.
    Remove(NzxtMode, usize),
    Effect(NzxtMode, NzxtEffect),
    /// A colour of the lighting's, which a swatch or the hue then sets.
    Slot(NzxtMode, usize),
    /// The round after the colours, which adds one.
    More(NzxtMode),
    Swatch(NzxtMode, usize),
    /// The hue strip, at a hue in degrees.
    Hue(NzxtMode, f32),
}

/// A cell of what the screen shows, in their order.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Cell {
    Liquid,
    Black,
    /// Picture `usize` of `nzxt.pictures`.
    Picture(usize),
    /// The last, which opens the file chooser to add pictures.
    Add,
}

impl Cell {
    /// The cells of a list of `pictures` pictures, in their order.
    fn all(pictures: usize) -> impl Iterator<Item = Cell> {
        [Cell::Liquid, Cell::Black]
            .into_iter()
            .chain((0..pictures).map(Cell::Picture))
            .chain([Cell::Add])
    }

    /// Where it comes among [`Cell::all`] of a list of `pictures`.
    fn index(self, pictures: usize) -> usize {
        match self {
            Cell::Liquid => 0,
            Cell::Black => 1,
            Cell::Picture(i) => 2 + i,
            Cell::Add => 2 + pictures,
        }
    }
}

/// What the presets need of the window between its draws, and what is
/// picked and held on them.
#[derive(Debug, Default)]
pub(super) struct Presets {
    /// The mode picked at the switch; none for the one that runs, which the
    /// window opens on, and goes back to as what runs changes.
    picked: Option<NzxtMode>,
    /// The NZXT mode the devices run, and why, as the window was last
    /// drawn: none before.
    running: Option<devices::Running>,
    /// The settings as the window was last drawn with, which a press reads
    /// the curves and the colours from, as it has no settings, and the
    /// layout the pictures.
    settings: Option<NzxtSettings>,
    held: Option<Held>,
    /// The lighting's colour that a swatch or the hue sets.
    slot: usize,
    /// The pump's curve's line and the fan's, as last drawn.
    drawn: [Drawn; 2],
}

/// A curve's handle while it is dragged, with the curve as the drag has it
/// so far, which is written once at the release, rather than at every step
/// of the drag, which would make the bars again each time.
#[derive(Debug)]
struct Held {
    path: &'static str,
    index: usize,
    points: Vec<(f32, f32)>,
}

/// The settings' start of every setting of mode `mode`'s preset.
fn prefix(mode: NzxtMode) -> &'static str {
    path!(mode, "")
}

/// The mode whose preset setting `path` is of, none for a setting of no
/// preset.
pub(super) fn preset_of(path: &str) -> Option<NzxtMode> {
    NzxtMode::ALL
        .into_iter()
        .find(|&m| path.starts_with(prefix(m)))
}

/// The room what a row says takes under its label, which has to be the
/// room [`Settings::row_height`] gives it.
fn said(lines: usize, m: Metrics) -> f32 {
    lines as f32 * m.about_line() + if lines > 0 { 6.0 } else { 0.0 }
}

/// Where a row's group holds what is in it across, inside its inset.
fn inner(p: &Placed) -> (f32, f32) {
    (p.group[0].x + p.m.inset(), p.group[1].x - p.m.inset())
}

/// Where the controls of the effect's and the colours' rows start across,
/// at the end of their group as a choice's segments are.
fn chips_start(x1: f32) -> f32 {
    x1 - CHIPS as f32 * SEGMENT
}

/// Where row `p`'s control starts, which the page's column of arrows
/// keeps clear of.
pub(super) fn control_start(p: &Placed, block: Block) -> f32 {
    match block {
        Block::Effect(_) | Block::Colours(_) => chips_start(inner(p).1),
        _ => inner(p).0,
    }
}

/// Where the words of a row with `block` end in a group whose inside ends
/// at `x1`: short of the controls that share their lines.
pub(super) fn words_end(block: Block, x1: f32, m: Metrics) -> Option<f32> {
    match block {
        Block::Effect(_) | Block::Colours(_) => Some(chips_start(x1) - m.inset()),
        _ => None,
    }
}

/// The switch of the modes, under the words of row `p`, and the middle of
/// the line under it.
fn switch_rect(p: &Placed) -> ([Point; 2], f32) {
    let (x0, _) = inner(p);
    let top = p.top() + said(p.lines, p.m) + 2.0;
    let r = rect(x0, top, x0 + 3.0 * MODE_W, top + looks::CHOICE);
    (r, top + looks::CHOICE + 12.0)
}

/// The editor of the curve on `source` in row `p`, its frame under a line
/// of words at least, which holds its arrow while it says nothing.
fn editor(p: &Placed, source: NzxtSource, channel: Channel) -> Editor {
    let (x0, x1) = inner(p);
    let top = p.top() + said(p.lines.max(1), p.m) + 4.0;
    let at = Point::new(x0 + CURVE_LEFT, top);
    let size = (x1 - 4.0 - at.x, CURVE_H);
    Editor::new(at, size, source, channel.least())
}

/// How many cells of pictures a line holds in a group whose inside is
/// `width` wide.
fn columns(width: f32) -> usize {
    (((width + CELL_GAP) / (CELL + CELL_GAP)).floor() as usize).max(1)
}

/// How many lines the cells of a list of `pictures` take, `columns` to a
/// line: every one, which [`MOST_PICTURES`] keeps to a page.
fn lines_of_cells(pictures: usize, columns: usize) -> usize {
    Cell::all(pictures).count().div_ceil(columns)
}

/// Cell `k` in row `p`, of [`Cell::all`].
fn cell_rect(p: &Placed, k: usize) -> [Point; 2] {
    let (x0, x1) = inner(p);
    let per = columns(x1 - x0);
    let top = p.top() + said(p.lines, p.m) + 2.0;
    let x = x0 + (k % per) as f32 * (CELL + CELL_GAP);
    let y = top + (k / per) as f32 * (CELL + CELL_GAP);
    rect(x, y, x + CELL, y + CELL)
}

/// The middle of the × at the top right of cell `k` in row `p`.
fn x_at(p: &Placed, k: usize) -> Point {
    let [a, b] = cell_rect(p, k);
    Point::new(b.x - X_IN, a.y + X_IN)
}

/// The effects' chips in row `p`: the first [`CHIPS`] on its first line,
/// the rest on the next, each with its box.
fn effect_rects(p: &Placed) -> Vec<(NzxtEffect, [Point; 2])> {
    let x0 = chips_start(inner(p).1);
    let half = looks::CHOICE / 2.0;
    (NzxtEffect::ALL.iter().enumerate())
        .map(|(i, &e)| {
            let (line, k) = (i / CHIPS, i % CHIPS);
            let y = p.middle + line as f32 * (looks::CHOICE + 6.0);
            let x = x0 + k as f32 * SEGMENT;
            (e, rect(x, y - half, x + SEGMENT, y + half))
        })
        .collect()
}

/// The middle of colour `i`'s round in row `p`, and of swatch `i`'s under
/// it.
fn round_at(p: &Placed, i: usize) -> Point {
    let x0 = chips_start(inner(p).1);
    Point::new(x0 + ROUND + i as f32 * ROUNDS, p.middle)
}

fn swatch_at(p: &Placed, i: usize) -> Point {
    let x0 = chips_start(inner(p).1);
    Point::new(x0 + ROUND + i as f32 * ROUNDS, p.middle + SWATCHES)
}

fn strip_rect(p: &Placed) -> [Point; 2] {
    let (_, x1) = inner(p);
    let y = p.middle + HUE_STRIP;
    rect(chips_start(x1), y - STRIP / 2.0, x1, y + STRIP / 2.0)
}

/// The colour of hue `h`, in degrees, at its fullest, as the strip shows
/// it.
fn hue(h: f32) -> Rgba {
    Hsv {
        h,
        s: 1.0,
        v: 1.0,
        a: 1.0,
    }
    .rgba()
}

fn list(colors: &[Rgba]) -> Value {
    Value::List(colors.iter().map(|&c| color_text(c)).collect())
}

fn text(word: &str) -> Value {
    Value::Text(word.to_owned())
}

impl Settings {
    /// Whether the window shows widget `name`'s part, or might among what
    /// the search found, which the shell draws it again for as what the
    /// part shows changes.
    pub fn shows(&self, name: &str) -> bool {
        self.searching() || self.area().parts.iter().any(|p| p.widget == Some(name))
    }

    /// The NZXT mode the devices run: normal while that isn't known yet.
    fn running(&self) -> NzxtMode {
        self.presets.running.map_or(NzxtMode::Normal, |r| r.mode)
    }

    /// The mode whose preset shows.
    fn preset_mode(&self) -> NzxtMode {
        self.presets.picked.unwrap_or_else(|| self.running())
    }

    /// Whether row `path` sets a preset other than the one that shows,
    /// which the layout leaves out.
    pub(super) fn another_preset(&self, path: &str) -> bool {
        preset_of(path).is_some_and(|m| m != self.preset_mode())
    }

    /// NZXT mode `mode`'s preset shows once the window is drawn again, as
    /// after a press on its segment of the switch.
    #[cfg(test)]
    pub(super) fn pick_preset(&mut self, mode: NzxtMode) {
        self.presets.picked = Some(mode);
    }

    /// Keeps what laying out and finding a press on the presets need of
    /// `config`, which neither has, and has the NZXT thread tell the shell
    /// what the part shows while it shows.
    pub(super) fn take_presets(&mut self, config: &Config) {
        // A change of what runs, by the power mode, the game mode or a pick,
        // moves the switch to the mode that runs now, which the user picks
        // another from afterwards as before.
        let running = devices::running();
        if running != self.presets.running {
            self.presets.picked = None;
            self.presets.slot = 0;
        }
        self.presets.running = running;
        devices::in_settings(self.shows(devices::NAME));
        self.presets.settings = Some(config.nzxt.clone());
    }

    /// The window closed: what was picked and held goes, and so do the
    /// pictures' thumbnails and a GIF's preview.
    pub(super) fn forget_presets(&mut self) {
        self.presets = Presets::default();
        devices::forget_thumbnails();
        devices::end_preview();
        devices::in_settings(false);
    }

    /// How many pictures `nzxt.pictures` lists, as the window was last
    /// drawn.
    fn pictures(&self) -> usize {
        (self.presets.settings.as_ref()).map_or(0, |s| s.pictures.len())
    }

    /// The height of a row with `block`, `lines` of words leading it or
    /// under its label, in a group that runs `across`.
    pub(super) fn block_height(&self, block: Block, lines: usize, (x0, x1): (f32, f32)) -> f32 {
        let m = self.m;
        let words = said(lines, m);
        match block {
            Block::Modes => words + looks::CHOICE + 26.0,
            Block::Curve(..) => said(lines.max(1), m) + 4.0 + CURVE_H + CURVE_UNDER,
            Block::Shows(_) => {
                let width = x1 - x0 - 2.0 * m.inset();
                let rows = lines_of_cells(self.pictures(), columns(width));
                let cells = rows as f32 * (CELL + CELL_GAP) - CELL_GAP;
                words + 2.0 + cells + 6.0 + m.about_line() + 4.0
            }
            Block::Effect(_) => (m.row() + words).max(m.row() + looks::CHOICE + 8.0),
            Block::Colours(_) => {
                let strip = m.row() / 2.0 + HUE_STRIP + STRIP / 2.0 + 10.0;
                (m.row() + words).max(strip)
            }
        }
    }

    /// The curve on `source` of `mode`'s `channel`, which row `p` shows: as
    /// a drag has it, while one is under way on it.
    fn points(
        &self,
        p: &Placed,
        mode: NzxtMode,
        channel: Channel,
        source: NzxtSource,
    ) -> Vec<(f32, f32)> {
        if let Some(held) = self.presets.held.as_ref().filter(|h| h.path == p.row.path) {
            return held.points.clone();
        }
        let Some(settings) = &self.presets.settings else {
            return Vec::new();
        };
        let curves = channel.curves(settings.preset(mode));
        match source {
            NzxtSource::Liquid => curves.liquid.clone(),
            NzxtSource::Cpu => curves.cpu.clone(),
        }
    }

    fn colors(&self, mode: NzxtMode) -> Vec<Rgba> {
        (self.presets.settings.as_ref())
            .map(|s| s.preset(mode).lighting.colors.clone())
            .unwrap_or_default()
    }

    /// The colours the lighting offers, the accent the window was last
    /// drawn in first and then the user's own, as many as the line holds.
    fn swatches(&self) -> Vec<Rgba> {
        let room = (CHIPS as f32 * SEGMENT / ROUNDS) as usize;
        let accent =
            (self.theme.as_ref()).map_or(Rgba::from_rgb(255, 255, 255, 1.0), |t| t.primary);
        (std::iter::once(accent).chain(self.palette.iter().copied()))
            .take(room)
            .collect()
    }

    /// What of row `p`'s block `local` is on, where it has one.
    pub(super) fn block_at(&self, p: &Placed, local: (f32, f32)) -> Option<super::layout::Hit> {
        let super::areas::Control::Nzxt(block) = p.row.control else {
            return None;
        };
        let at = Point::new(local.0, local.1);
        let hit = match block {
            Block::Modes => {
                let ([a, b], _) = switch_rect(p);
                contains([a, b], local).then(|| {
                    let i = ((local.0 - a.x) / MODE_W) as usize;
                    Hit::Mode(NzxtMode::ALL[i.min(2)])
                })
            }
            Block::Curve(mode, channel, source) => {
                let points = self.points(p, mode, channel, source);
                (editor(p, source, channel).hit(&points, at)).map(|h| Hit::Curve(p.row.path, h))
            }
            Block::Shows(mode) => {
                let n = self.pictures();
                // The × first, which lies over its cell's corner. It shows
                // as the pointer comes onto it, whether it came from its
                // cell or not.
                let near = |c: Point| (at.x - c.x).powi(2) + (at.y - c.y).powi(2) <= X_R.powi(2);
                let remove = (0..n).find(|&i| near(x_at(p, Cell::Picture(i).index(n))));
                remove.map(|i| Hit::Remove(mode, i)).or_else(|| {
                    (Cell::all(n).enumerate())
                        .find(|&(k, _)| contains(cell_rect(p, k), local))
                        .map(|(_, cell)| Hit::Cell(mode, cell))
                })
            }
            Block::Effect(mode) => (effect_rects(p).into_iter())
                .find(|&(_, r)| contains(r, local))
                .map(|(e, _)| Hit::Effect(mode, e)),
            Block::Colours(mode) => self.colour_at(p, mode, at),
        };
        hit.map(super::layout::Hit::Nzxt)
    }

    fn colour_at(&self, p: &Placed, mode: NzxtMode, at: Point) -> Option<Hit> {
        let near =
            |c: Point, r: f32| (at.x - c.x).powi(2) + (at.y - c.y).powi(2) <= (r + 2.0).powi(2);
        let n = self.colors(mode).len();
        let most =
            (self.presets.settings.as_ref()).map_or(0, |s| s.preset(mode).lighting.effect.colors());
        if let Some(i) = (0..n).find(|&i| near(round_at(p, i), ROUND)) {
            return Some(Hit::Slot(mode, i));
        }
        if n < most && near(round_at(p, n), ROUND) {
            return Some(Hit::More(mode));
        }
        let swatches = self.swatches().len();
        if let Some(i) = (0..swatches).find(|&i| near(swatch_at(p, i), SWATCH_R)) {
            return Some(Hit::Swatch(mode, i));
        }
        let [a, b] = strip_rect(p);
        let grown = rect(a.x, a.y - 3.0, b.x, b.y + 3.0);
        contains(grown, (at.x, at.y)).then_some(Hit::Hue(mode, (at.x - a.x) / (b.x - a.x) * 360.0))
    }

    pub(super) fn press_block(&mut self, hit: Hit, config: &Config, size: (f32, f32)) -> Response {
        let colors = |mode: NzxtMode| config.nzxt.preset(mode).lighting.colors.clone();
        match hit {
            Hit::Mode(mode) => {
                if mode == self.preset_mode() {
                    return Response::Nothing;
                }
                self.presets.picked = Some(mode);
                self.presets.slot = 0;
                Response::Redraw
            }
            Hit::Curve(path, h) => {
                let Some(p) = self.placed(size, path) else {
                    return Response::Nothing;
                };
                let super::areas::Control::Nzxt(Block::Curve(mode, channel, source)) =
                    p.row.control
                else {
                    return Response::Nothing;
                };
                let points = self.points(&p, mode, channel, source);
                let (points, index) = match h {
                    curve::Hit::Handle(i) => (points, i),
                    curve::Hit::Line(t, duty) => match curve::added(&points, (t, duty)) {
                        Some(more) => more,
                        None => return Response::Nothing,
                    },
                };
                self.presets.held = Some(Held {
                    path,
                    index,
                    points,
                });
                Response::Redraw
            }
            Hit::Cell(mode, Cell::Liquid) => {
                Response::Change(vec![(path!(mode, "screen.show"), text("liquid"))])
            }
            Hit::Cell(mode, Cell::Black) => {
                Response::Change(vec![(path!(mode, "screen.show"), text("black"))])
            }
            Hit::Cell(mode, Cell::Picture(i)) => {
                let Some(picture) = config.nzxt.pictures.get(i) else {
                    return Response::Nothing;
                };
                Response::Change(vec![
                    (path!(mode, "screen.show"), text("picture")),
                    (path!(mode, "screen.picture"), Value::Text(picture.clone())),
                ])
            }
            Hit::Cell(_, Cell::Add) => {
                // In the folder of the picture added last, where the next
                // most likely are.
                let last = config.nzxt.pictures.last().map_or("", String::as_str);
                chooser::open(PICTURES, Choose::Pictures, last);
                Response::Redraw
            }
            Hit::Remove(_, i) => removed(&config.nzxt, i),
            Hit::Effect(mode, effect) => {
                let mut change = vec![(path!(mode, "lighting.effect"), text(effect.value()))];
                // The colours an effect takes at most, which an effect that
                // takes none keeps for the next.
                let (colors, most) = (colors(mode), effect.colors());
                if most > 0 && colors.len() > most {
                    change.push((path!(mode, "lighting.colors"), list(&colors[..most])));
                    self.presets.slot = self.presets.slot.min(most - 1);
                }
                Response::Change(change)
            }
            Hit::Slot(_, i) => {
                self.presets.slot = i;
                Response::Redraw
            }
            Hit::More(mode) => {
                let mut more = colors(mode);
                let accent = self.swatches()[0];
                more.push(*more.last().unwrap_or(&accent));
                self.presets.slot = more.len() - 1;
                Response::Change(vec![(path!(mode, "lighting.colors"), list(&more))])
            }
            Hit::Swatch(mode, i) => match self.swatches().get(i) {
                Some(&color) => self.recolor(mode, colors(mode), color),
                None => Response::Nothing,
            },
            Hit::Hue(mode, h) => self.recolor(mode, colors(mode), hue(h)),
        }
    }

    /// The colour picked of `colors` set to `color`.
    fn recolor(&self, mode: NzxtMode, mut colors: Vec<Rgba>, color: Rgba) -> Response {
        let slot = self.presets.slot.min(colors.len().saturating_sub(1));
        let Some(c) = colors.get_mut(slot) else {
            return Response::Nothing;
        };
        *c = color;
        Response::Change(vec![(path!(mode, "lighting.colors"), list(&colors))])
    }

    /// A right press at `at` on the window `card`, which takes a curve's
    /// point or a lighting's colour away, as long as enough are left.
    pub fn press_right(
        &mut self,
        at: (f32, f32),
        card: [Point; 2],
        changes: &crate::changes::Changes,
    ) -> Response {
        let (local, size) = super::layout::local(at, card);
        let Some(super::layout::Hit::Nzxt(hit)) = self.hit(local, size, changes) else {
            return Response::Nothing;
        };
        match hit {
            Hit::Curve(path, curve::Hit::Handle(i)) => {
                let Some(p) = self.placed(size, path) else {
                    return Response::Nothing;
                };
                let super::areas::Control::Nzxt(Block::Curve(mode, channel, source)) =
                    p.row.control
                else {
                    return Response::Nothing;
                };
                let points = self.points(&p, mode, channel, source);
                match curve::removed(&points, i) {
                    Some(fewer) => Response::Change(vec![(path, Value::Points(fewer))]),
                    None => Response::Nothing,
                }
            }
            Hit::Slot(mode, i) => {
                let mut colors = self.colors(mode);
                if colors.len() <= 1 {
                    return Response::Nothing;
                }
                colors.remove(i);
                self.presets.slot = self.presets.slot.min(colors.len() - 1);
                Response::Change(vec![(path!(mode, "lighting.colors"), list(&colors))])
            }
            _ => Response::Nothing,
        }
    }

    /// Whether a curve's handle is held.
    pub(super) fn holding_block(&self) -> bool {
        self.presets.held.is_some()
    }

    /// The pointer at `local` in a window `size` large while a curve's
    /// handle is held: the point follows. Returns whether it moved.
    pub(super) fn drag_block(&mut self, local: (f32, f32), size: (f32, f32)) -> bool {
        let Some(path) = self.presets.held.as_ref().map(|h| h.path) else {
            return false;
        };
        let Some(p) = self.placed(size, path) else {
            return false;
        };
        let super::areas::Control::Nzxt(Block::Curve(_, channel, source)) = p.row.control else {
            return false;
        };
        let value = editor(&p, source, channel).value(Point::new(local.0, local.1));
        let Some(held) = &mut self.presets.held else {
            return false;
        };
        let moved = curve::dragged(&held.points, held.index, value);
        let changed = moved != held.points;
        held.points = moved;
        changed
    }

    /// The button went up while a curve's handle was held: the curve as it
    /// was dragged is written.
    pub(super) fn release_block(&mut self) -> Option<Response> {
        let held = self.presets.held.take()?;
        Some(Response::Change(vec![(
            held.path,
            Value::Points(held.points),
        )]))
    }

    // ── Drawing ──────────────────────────────────────────────────────────────

    pub(super) fn draw_block(&self, card: &mut Card, p: &Placed, block: Block, config: &Config) {
        let state = devices::state();
        match block {
            Block::Modes => self.draw_modes(card, p, config, state.as_ref()),
            Block::Curve(mode, channel, source) => {
                let points = self.points(p, mode, channel, source);
                let editor = editor(p, source, channel);
                let status = state.as_ref().and_then(|s| s.kraken.as_ref()?.status);
                let temperature = match source {
                    NzxtSource::Liquid => status.map(|st| st.liquid),
                    NzxtSource::Cpu => state.as_ref().and_then(|s| s.cpu),
                };
                // The device runs the curve of the preset in force alone, and
                // none where it refuses tonish's writes or the presets are off.
                let runs = (self.presets.running).is_some_and(|r| r.mode == mode)
                    && config.nzxt.control
                    && state.as_ref().is_some_and(|s| !s.denied);
                let reported = status.filter(|_| runs).map(|st| match channel {
                    Channel::Pump => st.pump.duty,
                    Channel::Fan => st.fan.duty,
                });
                let now = temperature.map(|temperature| curve::Now {
                    temperature,
                    reported,
                });
                let lit = match self.hovered {
                    Some(super::layout::Hit::Nzxt(Hit::Curve(path, h))) if path == p.row.path => {
                        Some(h)
                    }
                    _ => None,
                };
                let held = (self.presets.held.as_ref())
                    .filter(|h| h.path == p.row.path)
                    .map(|h| h.index);
                let drawn = &self.presets.drawn[channel as usize];
                let color = card.pen.theme.primary;
                editor.draw(card, &points, now, lit, held, color, drawn);
            }
            Block::Shows(mode) => self.draw_shows(card, p, mode, config, state.as_ref()),
            Block::Effect(mode) => {
                let effect = config.nzxt.preset(mode).lighting.effect;
                let rects = effect_rects(p);
                let words: Vec<&str> = NzxtEffect::ALL.iter().map(|e| e.title()).collect();
                let chosen = NzxtEffect::ALL.iter().position(|&e| e == effect);
                let lit =
                    (NzxtEffect::ALL.iter()).position(|&e| self.lit(Hit::Effect(mode, e).into()));
                for range in [0..CHIPS, CHIPS..NzxtEffect::ALL.len()] {
                    let [a, _] = rects[range.start].1;
                    let n = range.len();
                    let within =
                        |i: Option<usize>| i.filter(|i| range.contains(i)).map(|i| i - range.start);
                    let (at, c) = (card.at(a.x, a.y), card.looks());
                    looks::choice(
                        card.scene,
                        card.pen,
                        config.controls.choice,
                        at,
                        n as f32 * SEGMENT,
                        &words[range.clone()],
                        within(chosen),
                        within(lit),
                        c,
                    );
                }
            }
            Block::Colours(mode) => self.draw_colours(card, p, mode, config),
        }
    }

    /// The switch of the modes, the one whose preset shows chosen and the
    /// one that runs marked under it, and beside it, what keeps the devices
    /// from following.
    fn draw_modes(
        &self,
        card: &mut Card,
        p: &Placed,
        config: &Config,
        state: Option<&devices::State>,
    ) {
        let ([a, b], under) = switch_rect(p);
        let words = NzxtMode::ALL.map(NzxtMode::title);
        let shown = self.preset_mode();
        let chosen = NzxtMode::ALL.iter().position(|&m| m == shown);
        let lit = (NzxtMode::ALL.iter()).position(|&m| self.lit(Hit::Mode(m).into()));
        let (at, c) = (card.at(a.x, a.y), card.looks());
        let look = config.controls.choice;
        looks::choice(
            card.scene,
            card.pen,
            look,
            at,
            b.x - a.x,
            &words,
            chosen,
            lit,
            c,
        );
        let running = self.running();
        let i = NzxtMode::ALL
            .iter()
            .position(|&m| m == running)
            .unwrap_or(1);
        let x = a.x + (i as f32 + 0.5) * MODE_W;
        let size = card.m.small() - 0.5;
        let mark = match self.presets.running.map(|r| r.by) {
            Some(devices::By::GameMode) => format!("Running now: {}", devices::GAME_MODE),
            _ => "Running now".to_owned(),
        };
        // With the presets off, none runs.
        if config.nzxt.control {
            card.write(
                &mark,
                card.at(x, under),
                Align::Middle,
                size,
                card.accent(0.9),
            );
        }
        let (say, alert) = match state {
            Some(s) if s.denied => ("Needs access to the devices: see the book", true),
            Some(s) if s.looked && s.kraken.is_none() && !s.rgb => ("No NZXT device found", false),
            _ => return,
        };
        let x = b.x + 16.0;
        let room = p.group[1].x - p.m.inset() - x;
        let size = card.m.small();
        let say = card.pen.fit_in(Family::Sans, say, room, size);
        let ink = if alert {
            card.pen.theme.alert.alpha(card.fade)
        } else {
            card.ink(0.5)
        };
        card.write(&say, card.at(x, (a.y + b.y) / 2.0), Align::Start, size, ink);
    }

    /// The cells of what the screen shows, the one it shows ringed, the ×
    /// of the picture under the pointer, and the line under them.
    fn draw_shows(
        &self,
        card: &mut Card,
        p: &Placed,
        mode: NzxtMode,
        config: &Config,
        state: Option<&devices::State>,
    ) {
        let screen = &config.nzxt.preset(mode).screen;
        let side = (CELL * card.pen.scale).round() as usize;
        let pictures = devices::thumbnails(&config.nzxt.pictures, Some(side));
        let n = pictures.len();
        let (x0, x1) = inner(p);
        // The × lies over the gap beside its cell, which the next cell's
        // ring reaches into: it is drawn after every cell.
        let mut removing = None;
        for (k, cell) in Cell::all(n).enumerate() {
            let chosen = match cell {
                Cell::Liquid => screen.show == NzxtShows::Liquid,
                Cell::Black => screen.show == NzxtShows::Black,
                Cell::Picture(i) => {
                    screen.show == NzxtShows::Picture && screen.picture == pictures[i].path
                }
                Cell::Add => false,
            };
            let mut lit = self.lit(Hit::Cell(mode, cell).into());
            if let Cell::Picture(i) = cell {
                let on_x = self.lit(Hit::Remove(mode, i).into());
                if lit || on_x {
                    removing = Some((k, on_x));
                }
                lit |= on_x;
            }
            draw_cell(card, cell_rect(p, k), cell, &pictures, chosen, lit);
        }
        if let Some((k, on_x)) = removing {
            draw_x(card, x_at(p, k), on_x);
        }
        let rows = lines_of_cells(n, columns(x1 - x0));
        let [a, _] = cell_rect(p, 0);
        let y = a.y + rows as f32 * (CELL + CELL_GAP) - CELL_GAP + 6.0 + card.m.about_line() / 2.0;
        let (say, alert) = says(screen, state, &pictures);
        if say.is_empty() {
            return;
        }
        let size = card.m.about_size();
        let say = card.pen.fit_in(Family::Sans, &say, x1 - x0, size);
        let ink = if alert {
            card.pen.theme.alert.alpha(card.fade)
        } else {
            card.ink(0.45)
        };
        card.write_light(&say, card.at(x0, y), Align::Start, size, ink);
    }

    /// The preview of the GIF under the pointer, beside its cell in `rows`
    /// as laid out, where the view `[v0, v1]` has room, and over what lies
    /// there, at `now`. With none under the pointer, the last one ends.
    pub(super) fn draw_gif_preview(
        &self,
        card: &mut Card,
        rows: &[Placed],
        [v0, v1]: [Point; 2],
        config: &Config,
        now: Instant,
    ) {
        let pictures = &config.nzxt.pictures;
        let pointed = match self.hovered {
            Some(super::layout::Hit::Nzxt(Hit::Cell(mode, cell @ Cell::Picture(i)))) => {
                let gif = devices::thumbnails(pictures, None)
                    .get(i)
                    .is_some_and(|t| t.gif);
                (rows.iter())
                    .filter(|_| gif)
                    .find(|p| matches!(p.row.control, super::areas::Control::Nzxt(Block::Shows(m)) if m == mode))
                    .map(|p| (cell_rect(p, cell.index(pictures.len())), &pictures[i]))
            }
            _ => None,
        };
        let Some(([a, b], path)) = pointed else {
            devices::end_preview();
            return;
        };
        let mut x = b.x + PREVIEW_GAP;
        if x + PREVIEW > v1.x {
            x = a.x - PREVIEW_GAP - PREVIEW;
        }
        let y = ((a.y + b.y - PREVIEW) / 2.0).clamp(v0.y, (v1.y - PREVIEW).max(v0.y));
        let r = rect(x, y, x + PREVIEW, y + PREVIEW);
        let round = PREVIEW * devices::THUMBNAIL_ROUND;
        card.fill(r, round, card.pen.theme.raised.alpha(card.fade));
        let side = (PREVIEW * card.pen.scale).round() as usize;
        if let Some(frame) = devices::preview(path, side, now) {
            let scale = card.pen.scale;
            (card.scene).push(Bitmap::new(frame, card.at(x, y), scale, card.fade));
        }
        let band = 22.0;
        card.scene.push(RoundedRect {
            p0: card.at(x, y + PREVIEW - band),
            p1: card.at(x + PREVIEW, y + PREVIEW),
            radii: [0.0, 0.0, round, round],
            color: Rgba::from_rgb(0, 0, 0, 0.55 * card.fade),
        });
        let size = card.m.small() - 0.5;
        let name = devices::picture_name(path);
        let name = card.pen.fit_in(Family::Sans, name, PREVIEW - 16.0, size);
        let middle = y + PREVIEW - band / 2.0 - card.pen.capitals(0.0, size);
        let at = card.at(x + 8.0, middle);
        let white = Rgba::from_rgb(255, 255, 255, 0.95 * card.fade);
        card.write(&name, at, Align::Start, size, white);
        let outline = card.pen.theme.outline.alpha(card.fade);
        card.ring(r, [round; 4], 1.0, outline);
    }

    /// The lighting's colours, the one a swatch or the hue sets ringed, the
    /// round that adds one, the swatches under them and the hue strip.
    fn draw_colours(&self, card: &mut Card, p: &Placed, mode: NzxtMode, config: &Config) {
        let lighting = &config.nzxt.preset(mode).lighting;
        let most = lighting.effect.colors();
        let n = lighting.colors.len();
        let slot = self.presets.slot.min(n.saturating_sub(1));
        for (i, &c) in lighting.colors.iter().enumerate() {
            let center = round_at(p, i);
            let center = card.at(center.x, center.y);
            if i == slot {
                let ring = Circle {
                    center,
                    r: ROUND + 3.0,
                    color: card.ink(0.85),
                };
                card.scene.push(ring.outline(1.5, card.ink(0.85)));
            }
            let grow = if self.lit(Hit::Slot(mode, i).into()) {
                1.0
            } else {
                0.0
            };
            card.scene.push(Circle {
                center,
                r: ROUND + grow,
                color: c.faded(card.fade),
            });
        }
        if n < most {
            let center = round_at(p, n);
            let lit = self.lit(Hit::More(mode).into());
            card.scene.push(Circle {
                center: card.at(center.x, center.y),
                r: ROUND,
                color: card.ink(if lit { 0.14 } else { 0.07 }),
            });
            let size = 13.0;
            let y = center.y - card.pen.capitals(0.0, size);
            card.write(
                "+",
                card.at(center.x, y),
                Align::Middle,
                size,
                card.ink(0.6),
            );
        }
        let say = if n >= most && most > 1 {
            format!("{most} at most")
        } else {
            String::new()
        };
        if !say.is_empty() {
            let x = round_at(p, n).x + 2.0;
            let size = card.m.small() - 0.5;
            card.write(
                &say,
                card.at(x, p.middle),
                Align::Start,
                size,
                card.ink(0.4),
            );
        }
        for (i, swatch) in self.swatches().into_iter().enumerate() {
            let center = swatch_at(p, i);
            let grow = if self.lit(Hit::Swatch(mode, i).into()) {
                1.0
            } else {
                0.0
            };
            let dot = Circle {
                center: card.at(center.x, center.y),
                r: SWATCH_R + grow,
                color: swatch.faded(card.fade),
            };
            card.scene.push(dot);
            card.scene.push(dot.outline(1.0, card.ink(0.22)));
        }
        let [a, b] = strip_rect(p);
        let piece = (b.x - a.x) / HUES as f32;
        for k in 0..HUES {
            let x = a.x + piece * k as f32;
            let round = |end: bool| if end { STRIP / 2.0 } else { 0.0 };
            let (first, last) = (round(k == 0), round(k + 1 == HUES));
            card.scene.push(RoundedRect {
                p0: card.at(x, a.y),
                p1: card.at(x + piece + 0.5, b.y),
                radii: [first, last, last, first],
                color: hue((k as f32 + 0.5) / HUES as f32 * 360.0).faded(card.fade),
            });
        }
        if let Some(super::layout::Hit::Nzxt(Hit::Hue(m, h))) = self.hovered
            && m == mode
        {
            let x = a.x + h / 360.0 * (b.x - a.x);
            card.fill(
                rect(x - 1.0, a.y - 3.0, x + 1.0, b.y + 3.0),
                1.0,
                card.ink(0.85),
            );
        }
    }
}

impl From<Hit> for super::layout::Hit {
    fn from(hit: Hit) -> Self {
        super::layout::Hit::Nzxt(hit)
    }
}

/// Picture `i` taken off `settings.pictures`, and the presets that showed
/// it turned to the liquid, in one change.
fn removed(settings: &NzxtSettings, i: usize) -> Response {
    let mut pictures = settings.pictures.clone();
    if i >= pictures.len() {
        return Response::Nothing;
    }
    let gone = pictures.remove(i);
    // A list written by hand may hold it twice.
    let left = pictures.contains(&gone);
    let mut change = vec![(PICTURES, Value::List(pictures))];
    for mode in NzxtMode::ALL {
        let screen = &settings.preset(mode).screen;
        if !left && screen.show == NzxtShows::Picture && screen.picture == gone {
            change.push((path!(mode, "screen.show"), text("liquid")));
        }
    }
    Response::Change(change)
}

/// `pictures` with every one of the `files` chosen that it doesn't hold
/// yet after them, in one change; none where it holds them all already,
/// and an error where that makes more than [`MOST_PICTURES`].
pub(super) fn added(
    pictures: &[String],
    files: Vec<String>,
) -> Result<Vec<(&'static str, Value)>, String> {
    let mut list = pictures.to_vec();
    for file in files {
        if !list.contains(&file) {
            list.push(file);
        }
    }
    if list.len() == pictures.len() {
        return Ok(Vec::new());
    }
    // More would leave the settings file broken: its check refuses them.
    if list.len() > MOST_PICTURES {
        return Err(format!(
            "that makes {} pictures, more than the {MOST_PICTURES} the screen keeps",
            list.len()
        ));
    }
    Ok(vec![(PICTURES, Value::List(list))])
}

/// The line under the cells, and whether it is a warning: how a send goes,
/// why the last one failed, the chooser while it is open or why it failed,
/// a picture shown that the list doesn't hold, a black screen, or how many
/// pictures there are.
fn says(
    screen: &NzxtScreen,
    state: Option<&devices::State>,
    pictures: &[Thumbnail],
) -> (String, bool) {
    let mb = |bytes: usize| bytes as f32 / 1e6;
    if let Some((gone, total)) = state.and_then(|s| s.sending) {
        let say = format!(
            "Sending {:.1} of {:.1} MB to the screen",
            mb(gone),
            mb(total)
        );
        return (say, false);
    }
    if let Some(why) = state.and_then(|s| s.unsent.as_ref()) {
        return (format!("Not sent: {why}"), true);
    }
    if chooser::choosing(PICTURES) {
        return ("Choosing pictures…".to_owned(), false);
    }
    if let Some(why) = chooser::failed(PICTURES) {
        return (format!("Choosing failed: {why}"), true);
    }
    match screen.show {
        NzxtShows::Picture if !pictures.iter().any(|p| p.path == screen.picture) => {
            let name = devices::picture_name(&screen.picture);
            return (format!("{name} isn't one of the pictures"), true);
        }
        NzxtShows::Black => return ("The screen is black, its backlight off".to_owned(), false),
        _ => {}
    }
    let say = match pictures.len() {
        0 => "No pictures yet: + adds PNGs, JPEGs and GIFs".to_owned(),
        1 => "1 picture · PNGs, JPEGs and GIFs".to_owned(),
        n => format!("{n} pictures · PNGs, JPEGs and GIFs"),
    };
    (say, false)
}

/// Cell `cell` in `[a, b]`, of `pictures` where it is one: the liquid's
/// droplet, black's disc, a picture's thumbnail, a GIF's with a mark, or
/// the + that adds pictures; ringed in the accent where it is the one
/// shown.
fn draw_cell(
    card: &mut Card,
    [a, b]: [Point; 2],
    cell: Cell,
    pictures: &[Thumbnail],
    chosen: bool,
    lit: bool,
) {
    let r = (b.x - a.x) * devices::THUMBNAIL_ROUND;
    let tile = RoundedRect {
        p0: card.at(a.x, a.y),
        p1: card.at(b.x, b.y),
        radii: [r; 4],
        color: card.ink(if lit { 0.12 } else { 0.06 }),
    };
    let centre = card.at((a.x + b.x) / 2.0, (a.y + b.y) / 2.0);
    let icon = Point::new(centre.x, centre.y - 7.0);
    let word = |card: &mut Card, word: &str| {
        let size = 9.5;
        let at = Point::new(centre.x, centre.y + 15.0 - card.pen.capitals(0.0, size));
        card.write(word, at, Align::Middle, size, card.ink(0.65));
    };
    match cell {
        Cell::Liquid => {
            card.scene.push(tile);
            let ink = card.accent(1.0);
            card.icon(Symbol::Droplet, icon, 20.0, ink);
            word(card, "Liquid");
        }
        Cell::Black => {
            card.scene.push(tile);
            let disc = Circle {
                center: icon,
                r: 9.5,
                color: Rgba::from_rgb(0, 0, 0, card.fade),
            };
            card.scene.push(disc);
            let outline = card.pen.theme.outline.alpha(card.fade);
            card.scene.push(disc.outline(1.0, outline));
            word(card, "Black");
        }
        Cell::Add => {
            if lit {
                card.scene.push(RoundedRect {
                    color: card.ink(0.06),
                    ..tile
                });
            }
            card.scene.push(tile.outline(1.0, card.ink(0.18)));
            let ink = if lit { card.accent(1.0) } else { card.ink(0.6) };
            card.icon(Symbol::Plus, icon, 18.0, ink);
            word(card, "Add");
        }
        Cell::Picture(i) => match &pictures[i].pixmap {
            Some(pixmap) => {
                let fade = card.fade * if lit { 0.85 } else { 1.0 };
                let scale = card.pen.scale;
                (card.scene).push(Bitmap::new(pixmap.clone(), card.at(a.x, a.y), scale, fade));
                if pictures[i].gif {
                    let corner = card.at(b.x, b.y);
                    gif_mark(card, corner);
                }
            }
            None => {
                card.scene.push(tile);
                if pictures[i].broken {
                    let ink = card.ink(0.4);
                    card.icon(Symbol::Close, centre, 12.0, ink);
                }
            }
        },
    }
    if chosen {
        let ring = 2.0;
        let around = RoundedRect {
            p0: card.at(a.x - ring, a.y - ring),
            p1: card.at(b.x + ring, b.y + ring),
            radii: [r + ring; 4],
            color: Rgba::from_rgb(0, 0, 0, 0.0),
        };
        card.scene.push(around.outline(ring, card.accent(1.0)));
    }
}

/// The × that takes a picture off, its middle at `c`: red while the
/// pointer is `on` it.
fn draw_x(card: &mut Card, c: Point, on: bool) {
    let theme = card.pen.theme;
    let (fill, ink) = if on {
        (theme.bad, theme.surface)
    } else {
        (theme.raised, theme.on_surface)
    };
    let disc = Circle {
        center: card.at(c.x, c.y),
        r: X_R,
        color: fill.alpha(card.fade),
    };
    card.scene.push(disc);
    if !on {
        card.scene
            .push(disc.outline(1.0, theme.outline.alpha(card.fade)));
    }
    card.icon(Symbol::Close, disc.center, 10.0, ink.alpha(card.fade));
}

/// "GIF" on a dark chip at the bottom right corner `b` of a picture, on
/// the scene.
fn gif_mark(card: &mut Card, b: Point) {
    let size = 8.0;
    let w = card.pen.width("GIF", size) + 6.0;
    let p1 = Point::new(b.x - 3.0, b.y - 3.0);
    let p0 = Point::new(p1.x - w, p1.y - 12.0);
    card.scene.push(RoundedRect {
        p0,
        p1,
        radii: [3.0; 4],
        color: Rgba::from_rgb(0, 0, 0, 0.6 * card.fade),
    });
    let middle = Point::new((p0.x + p1.x) / 2.0, (p0.y + p1.y) / 2.0);
    let at = Point::new(middle.x, middle.y - card.pen.capitals(0.0, size));
    let white = Rgba::from_rgb(255, 255, 255, 0.95 * card.fade);
    card.write("GIF", at, Align::Middle, size, white);
}
