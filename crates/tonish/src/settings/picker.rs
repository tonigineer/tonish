use renderer::Point;

use super::areas::Kind;
use super::draw::Card;
use super::layout::{Hit, rect};
use super::*;
use crate::config::{self, Config};
use crate::fonts::Family;
use crate::icons::sets::IconSet;
use crate::icons::symbols::{IconStyle, Symbol, Symbols};
use crate::looks::{self, Look};
use crate::widgets::Align;

/// The icons a sample of an icon style or set shows, their box, and the
/// room between two.
const SAMPLES: [Symbol; 5] = [
    Symbol::Cpu,
    Symbol::Speaker(2),
    Symbol::Bluetooth,
    Symbol::Wifi(3),
    Symbol::Shield,
];
const SAMPLE: f32 = 18.0;
const SAMPLE_GAP: f32 = 8.0;

/// Whether `kind` picks how tonish's icons look, whose picker is as large
/// as its samples, where the controls' pickers span the column to give
/// theirs the room they need.
fn of_icons(kind: Kind) -> bool {
    matches!(kind, Kind::Icons(_) | Kind::IconSet(_))
}

/// The narrowest an option's box is, and how high one is in a picker sized
/// to its options: room for a toggle beside a slider, or for a name over a
/// row of the icons' samples.
fn cell(kind: Kind) -> (f32, f32) {
    if of_icons(kind) {
        let samples = SAMPLES.len() as f32 * (SAMPLE + SAMPLE_GAP) - SAMPLE_GAP;
        (samples + 20.0, 56.0)
    } else {
        (232.0, 84.0)
    }
}

/// How far an option's sample has its middle above its box's foot.
fn foot(kind: Kind) -> f32 {
    if of_icons(kind) {
        10.0 + SAMPLE / 2.0
    } else {
        14.0
    }
}

/// How many options a picker for `kind` `w` wide has in a line: as many as
/// fit at their narrowest, from two to six of the controls', and up to all
/// of the icons'.
fn across(kind: Kind, w: f32) -> usize {
    let (narrowest, _) = cell(kind);
    let most = if of_icons(kind) { kind.count() } else { 6 };
    let least = if of_icons(kind) { 1 } else { 2 };
    // Half a pixel over, so that a picker made exactly as wide as its boxes
    // keeps them all on the line, whatever the sum's rounding.
    let fit = ((w - 20.0 + 8.0 + 0.5) / (narrowest + 8.0)).floor() as usize;
    fit.clamp(least, most)
}

/// How many of `kind`'s options the picker `[s0, s1]` has in a line: as
/// many as fit across, and for the controls more while its lines are too
/// short for a look's name over its sample, as in a narrow window, as
/// long as they stay wide enough for the sample.
fn per_line([s0, s1]: [Point; 2], kind: Kind) -> usize {
    let count = kind.count();
    let (w, h) = (s1.x - s0.x - 20.0, s1.y - s0.y - 40.0);
    let wide = |n: usize| (w - 8.0 * (n - 1) as f32) / n as f32;
    let high = |n: usize| {
        let lines = count.div_ceil(n);
        (h - 6.0 * (lines - 1) as f32) / lines as f32
    };
    let mut n = across(kind, s1.x - s0.x);
    while !of_icons(kind) && high(n) < SHORTEST && wide(n + 1) >= NARROWEST {
        n += 1;
    }
    n
}

/// The least a look's box needs for its name over its sample, and for the
/// sample of a toggle beside a slider.
const SHORTEST: f32 = 42.0;
const NARROWEST: f32 = 110.0;

/// How wide a picker for `kind` is in a column `w` wide: the whole column
/// for the controls, and for the icons as wide as the boxes on one line.
pub(super) fn picker_width(kind: Kind, w: f32) -> f32 {
    if !of_icons(kind) {
        return w;
    }
    let n = across(kind, w) as f32;
    let boxes = n * cell(kind).0 + (n - 1.0) * 8.0 + 20.0;
    boxes.min(w)
}

/// How high a picker for `kind` in a column `w` wide is, for all its
/// options.
pub(super) fn picker_height(kind: Kind, w: f32) -> f32 {
    let lines = kind.count().div_ceil(across(kind, w)) as f32;
    30.0 + lines * cell(kind).1 + (lines - 1.0) * 6.0 + 10.0
}

/// The box of option `i` of `kind`'s in an open picker's box `sheet`, as
/// many to a line as fit, in their order.
pub(super) fn look_rect(sheet @ [s0, s1]: [Point; 2], kind: Kind, i: usize) -> [Point; 2] {
    let (x0, y0, x1, y1) = (s0.x + 10.0, s0.y + 30.0, s1.x - 10.0, s1.y - 10.0);
    let count = kind.count();
    let cols = per_line(sheet, kind);
    let lines = count.div_ceil(cols);
    let w = (x1 - x0 - 8.0 * (cols - 1) as f32) / cols as f32;
    let h = (y1 - y0 - 6.0 * (lines - 1) as f32) / lines as f32;
    let (x, y) = (
        x0 + (i % cols) as f32 * (w + 8.0),
        y0 + (i / cols) as f32 * (h + 6.0),
    );
    rect(x, y, x + w, y + h)
}

impl Settings {
    /// A press on `hit` while the picker for `kind` is open.
    pub(super) fn press_picker(
        &mut self,
        kind: Kind,
        hit: Option<Hit>,
        config: &Config,
    ) -> Response {
        match hit {
            // A dimmed style would change nothing the set draws, so it takes
            // no press, and the picker stays open for one that does.
            Some(Hit::Look(i)) if dimmed(kind, i, config) => Response::Nothing,
            Some(Hit::Look(i)) => {
                self.picking = None;
                Response::Change(kind.changes(i))
            }
            Some(Hit::Sheet) => Response::Nothing,
            // A press beside the picker closes it.
            _ => {
                self.picking = None;
                Response::Redraw
            }
        }
    }

    /// The open picker, over the part: every look drawn as it is, the
    /// chosen one ringed in the accent.
    pub(super) fn draw_picker(
        &self,
        card: &mut Card,
        size: (f32, f32),
        kind: Kind,
        config: &Config,
    ) {
        let s = self.sheet(size);
        card.fill(s, 10.0, card.pen.theme.surface.alpha(card.fade));
        card.fill(s, 10.0, card.ink(0.05));
        let [s0, _] = s;
        let title = card.at(s0.x + 14.0, s0.y + 16.0);
        let title_ink = card.ink(0.5);
        card.write(kind.name(), title, Align::Start, self.m.small(), title_ink);
        if let Some(note) = note(kind, config) {
            let size = self.m.small();
            let from = 14.0 + card.pen.width(kind.name(), size) + card.pen.width("  ", size);
            let room = s[1].x - s0.x - from - 14.0;
            let note = card.pen.fit_in(Family::Sans, &note, room, size);
            let at = card.at(s0.x + from, s0.y + 16.0);
            card.write(&note, at, Align::Start, size, card.ink(0.35));
        }
        let chosen = kind.chosen(config);
        for i in 0..kind.count() {
            let r = look_rect(s, kind, i);
            let lit = self.lit(Hit::Look(i)) && !dimmed(kind, i, config);
            let a = if lit { 0.09 } else { 0.05 };
            card.fill(r, 8.0, card.ink(a));
            let [r0, r1] = r;
            if chosen == Some(i) {
                card.ring(r, [8.0; 4], 1.5, card.accent(1.0));
            }
            let label = format!("{} {}", i + 1, kind.option_name(i));
            let top = card.at(r0.x + 10.0, r0.y + 12.0);
            // The icons' boxes are as narrow as their samples, which the
            // longest name, Solar Bold Duotone's in a wide font, outgrows.
            let (size, room) = (self.m.small(), r1.x - r0.x - 20.0);
            let size = size * (room / card.pen.width(&label, size)).min(1.0);
            let strength = if dimmed(kind, i, config) { DIMMED } else { 1.0 };
            card.write(&label, top, Align::Start, size, card.ink(0.8 * strength));
            let bottom = card.at(r0.x + 10.0, r1.y - foot(kind));
            let width = r1.x - r0.x - 20.0;
            let fade = card.fade;
            card.fade *= strength;
            preview(card, (kind, i), config, bottom, width, Align::Start);
            card.fade = fade;
        }
    }
}

/// How strongly a style the applied set draws as plainly as Line shows,
/// its name and its sample, against one the set draws in a way of its own.
const DIMMED: f32 = 0.4;

/// The set and the style option `i` of `kind`'s would draw the icons in:
/// the applied set in each style, and each set in the style chosen. The
/// shell's, a widget's first option, gives what the shell has of it.
fn drawn_in(kind: Kind, i: usize, config: &Config) -> (IconSet, IconStyle) {
    let (set, style) = kind.icons(config);
    match (kind, kind.option_value(i)) {
        (Kind::Icons(_), config::SHELL) => (set, config.icons.style),
        (_, config::SHELL) => (config.icons.set, style),
        (Kind::Icons(_), value) => (set, style_of(value).unwrap_or(style)),
        (_, value) => (set_of(value).unwrap_or(set), style),
    }
}

/// Whether option `i` is a style that does nothing in the applied icon
/// set, which shows dimmed and takes no press: one the set draws as it
/// draws Line. Which styles are dimmed must not change with the choice, or
/// a style could be pressed at one time and not at another, so three are
/// never dimmed whatever the set: the chosen one, Line itself where the
/// set takes Glow's halo, which is the way back from Glow, and the shell's
/// in a widget's picker, which is the way back from a style of its own.
fn dimmed(kind: Kind, i: usize, config: &Config) -> bool {
    let Kind::Icons(_) = kind else {
        return false;
    };
    let (set, style) = drawn_in(kind, i, config);
    let takes_glow = !IconStyle::Glow.same_in(IconStyle::Line, set);
    let plain = style == IconStyle::Line && takes_glow;
    kind.chosen(config) != Some(i)
        && kind.option_value(i) != config::SHELL
        && set != IconSet::Tonish
        && !plain
        && style.same_in(IconStyle::Line, set)
}

/// What a style's picker says beside its name while an icon set is
/// applied, whose drawings take no style but Glow's halo, and none at all
/// where the set keeps its own colours.
fn note(kind: Kind, config: &Config) -> Option<String> {
    let Kind::Icons(_) = kind else {
        return None;
    };
    let (set, _) = kind.icons(config);
    let takes = match set {
        IconSet::Tonish => return None,
        _ if IconStyle::Glow.same_in(IconStyle::Line, set) => "takes no style",
        _ => "takes only Glow's halo",
    };
    Some(format!("{} {takes}", set.name()))
}

/// The style the settings write as `value`.
fn style_of(value: &str) -> Option<IconStyle> {
    IconStyle::ALL.into_iter().find(|s| s.value() == value)
}

/// The set the settings write as `value`.
fn set_of(value: &str) -> Option<IconSet> {
    IconSet::ALL.into_iter().find(|s| s.value() == value)
}

/// What option `i` makes of what `kind` picks for, as a picker shows it:
/// `width` wide from `at`, its middle across, aligned at its start or its
/// end.
pub(super) fn preview(
    card: &mut Card,
    (kind, i): (Kind, usize),
    config: &Config,
    at: Point,
    width: f32,
    align: Align,
) {
    let look = || Look::ALL[i];
    let (c, fade) = (card.looks(), card.fade);
    let (scene, pen) = (&mut *card.scene, &mut *card.pen);
    let x = |w: f32| if align == Align::End { at.x - w } else { at.x };
    match kind {
        Kind::Icons(_) | Kind::IconSet(_) => {
            let (set, style) = drawn_in(kind, i, config);
            let symbols = Symbols {
                set,
                style,
                side: SAMPLE,
                ..Symbols::from_config(config)
            };
            let color = symbols.rest(pen.theme).faded(fade);
            let n = ((width + SAMPLE_GAP) / (SAMPLE + SAMPLE_GAP)).floor() as usize;
            let n = n.min(SAMPLES.len());
            let step = SAMPLE + SAMPLE_GAP;
            let start = x(n as f32 * step - SAMPLE_GAP);
            for (j, &symbol) in SAMPLES[..n].iter().enumerate() {
                let center = Point::new(start + SAMPLE / 2.0 + j as f32 * step, at.y);
                symbols.draw(scene, pen, symbol, center, SAMPLE, color);
            }
        }
        Kind::Slider => {
            let w = width.min(150.0);
            let origin = Point::new(x(w), at.y - looks::SLIDER / 2.0);
            looks::slider(scene, look(), origin, w, 0.6, false, false, c);
        }
        Kind::Toggle => {
            let (w, h) = looks::TOGGLE;
            let both = 2.0 * w + 8.0;
            let start = x(both);
            let on = Point::new(start, at.y - h / 2.0);
            looks::toggle(scene, look(), on, true, false, c);
            let off = Point::new(start + w + 8.0, at.y - h / 2.0);
            looks::toggle(scene, look(), off, false, false, c);
        }
        Kind::Choice => {
            let w = width.min(140.0);
            let origin = Point::new(x(w), at.y - looks::CHOICE / 2.0);
            looks::choice(
                scene,
                pen,
                look(),
                origin,
                w,
                &["One", "Two"],
                Some(0),
                None,
                c,
            );
        }
        Kind::Family => {
            let (tw, th) = looks::TOGGLE;
            let w = (width - tw - 10.0).clamp(0.0, 110.0);
            let start = x(tw + 10.0 + w);
            let on = Point::new(start, at.y - th / 2.0);
            looks::toggle(scene, look(), on, true, false, c);
            let origin = Point::new(start + tw + 10.0, at.y - looks::SLIDER / 2.0);
            looks::slider(scene, look(), origin, w, 0.6, false, false, c);
        }
    }
}
