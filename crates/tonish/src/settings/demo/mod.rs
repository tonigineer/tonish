//! The animations of the motions' settings, beside them. They are all one
//! journey of a panel, which grows out of the bar, is pulled off it and
//! folds away, so that they read as one, each marking its own part of the
//! way. They compare rather
//! than cycle: the presets all at once, side by side, and any other motion
//! as it is, beside what its slider makes of it while it is dragged, and
//! after it is let go, until the setting is reset or another is looked at.
//!
//! The pictures are drawn with the shell's own sums, the renderer's liquid
//! with the neck and the waves of [`liquid`](crate::liquid), and its
//! springs, so that they look and move as the bar and the panels do. Each
//! of their shapes has a form the GPU draws, since they change in every
//! frame.

mod marks;
mod motion;
#[cfg(test)]
mod tests;

use renderer::{Bitmap, Point, Rect, Rgba, RoundedRect, Scene, Shape};

use super::areas::{Control, Row};
use crate::changes::Value;
use crate::config::Config;
use crate::hang;
use crate::panel::Orientation;
use crate::theme::Theme;
use crate::wallpaper::{self, Piece};
use crate::widgets::{Align, Pen};

/// The line over each picture, which names it, the one under them, which
/// says what the setting does, and the bezel round each picture, which the
/// Sound area's previews have too, as round as a monitor's corners.
const LEGEND: f32 = 22.0;
const CAPTION: f32 = 20.0;
pub(super) const BEZEL: f32 = 6.0;
pub(super) const BEZEL_ROUND: f32 = 8.0;

/// The desk a picture of the monitor lies on: opaque, so that what is
/// drawn over it looks as it does on the monitor, not through it.
pub(super) fn desk(t: &Theme) -> Rgba {
    t.surface.mix(t.on_surface, 0.13)
}

/// A bezel's colour: the card's the settings are on, apart from that card.
pub(super) fn bezel(t: &Theme) -> Rgba {
    t.surface.mix(t.on_surface, 0.06)
}

/// The wallpaper's part `part` of the monitor, in tonish's pixels, over the
/// box `[p0, p1]` on `scene`, `scale` physical pixels to one of tonish's,
/// its corners rounded `round`, faded in by `fade`. Returns whether it was
/// drawn: until its piece arrives, or without a wallpaper, the picture
/// paints what it would without one. A piece appears without a cross-fade,
/// which would ask for frames of its own for that one moment.
pub(super) fn wallpaper(
    scene: &mut Scene,
    [p0, p1]: [Point; 2],
    part: [Point; 2],
    scale: f32,
    round: f32,
    fade: f32,
) -> bool {
    // From the box's size rather than its corners' pixels, so that the
    // piece keeps its size as the page scrolls by parts of a pixel.
    let px = |v: f32| (v * scale).round().max(0.0) as usize;
    let size = (px(p1.x - p0.x), px(p1.y - p0.y));
    match wallpaper::piece(part, size, round * scale) {
        Piece::Ready(pixmap) => {
            scene.push(Bitmap::new(pixmap, p0, scale, fade));
            true
        }
        Piece::Coming | Piece::None => false,
    }
}

/// How high a demo `width` wide is: two rows of two pictures, each shaped
/// as a monitor, which the presets fill; the other motions use the first.
pub(super) fn height(width: f32) -> f32 {
    2.0 * (LEGEND + picture_height(width)) + GAP + CAPTION
}

/// How wide each picture is in a demo `width` wide, two to a row.
fn picture_width(width: f32) -> f32 {
    (width - GAP) / 2.0
}

/// How high each picture is in a demo `width` wide, sixteen by nine.
fn picture_height(width: f32) -> f32 {
    picture_width(width) * 9.0 / 16.0
}

/// The room between two pictures side by side.
const GAP: f32 = 10.0;

const SMALL: f32 = 10.5;

/// A picture being drawn: the settings with the value it shows, its box
/// on the monitor, inside its bezel, how many seconds into the journey it
/// is, and what the caption says the value does.
struct Ctx<'a, 'b> {
    scene: &'a mut Scene,
    pen: &'a mut Pen<'b>,
    t: Theme,
    stage: [Point; 2],
    c: Config,
    phase: f32,
    fade: f32,
    said: Option<String>,
    /// The farthest any picture beside this one pulls its panel, which
    /// every one has room for.
    farthest: f32,
}

/// Logical pixels on the monitor `s` times as large from `o` on the stage.
#[derive(Clone, Copy, Debug)]
struct View {
    o: Point,
    s: f32,
}

impl View {
    fn p(&self, x: f32, y: f32) -> Point {
        Point::new(self.o.x + x * self.s, self.o.y + y * self.s)
    }

    fn rect(&self, [a, b]: [Point; 2]) -> [Point; 2] {
        [self.p(a.x, a.y), self.p(b.x, b.y)]
    }
}

impl Ctx<'_, '_> {
    fn size(&self) -> (f32, f32) {
        let [a, b] = self.stage;
        (b.x - a.x, b.y - a.y)
    }

    fn phase(&self) -> f32 {
        self.phase
    }

    fn say(&mut self, s: impl Into<String>) {
        self.said = Some(s.into());
    }

    fn push(&mut self, shape: impl Shape + 'static) {
        self.scene.push(shape);
    }

    fn rect(&mut self, (x0, y0): (f32, f32), (x1, y1): (f32, f32), color: Rgba) {
        self.push(Rect {
            p0: Point::new(x0, y0),
            p1: Point::new(x1, y1),
            color,
        });
    }

    /// What `v` shows of the monitor over the whole stage: the wallpaper
    /// on the desk, which shows until it arrives, without one, and past the
    /// monitor's edges.
    fn backdrop(&mut self, v: View) {
        let [a, b] = self.stage;
        let color = self.desk();
        self.rect((a.x, a.y), (b.x, b.y), color);
        let part = [
            Point::new(0.0, 0.0),
            Point::new((b.x - a.x) / v.s, (b.y - a.y) / v.s),
        ];
        wallpaper(self.scene, self.stage, part, self.pen.scale, 0.0, self.fade);
    }

    fn desk(&self) -> Rgba {
        desk(&self.t).alpha(self.fade)
    }

    fn fill(&self) -> Rgba {
        self.t.surface.alpha(self.fade)
    }

    fn line(&self) -> Rgba {
        hang::line_color(self.c.border_color, &self.t).faded(self.fade)
    }

    fn mark(&self, a: f32) -> Rgba {
        self.t.primary.alpha(a * self.fade)
    }

    fn ink(&self, a: f32) -> Rgba {
        self.t.on_surface.alpha(a * self.fade)
    }

    /// The stage as `real_h` logical pixels of the monitor from top to
    /// bottom, from its top-left corner, or as `real_w` across, on a stage
    /// too narrow for that.
    fn strip(&self, real_h: f32, real_w: f32) -> View {
        let (w, h) = self.size();
        View {
            o: self.stage[0],
            s: (h / real_h).min(w / real_w),
        }
    }

    fn write(&mut self, text: &str, at: Point, align: Align, size: f32, color: Rgba) {
        self.pen.write(self.scene, text, at, align, size, color);
    }
}

/// Setting `row`'s demo in the box `[r0, r1]` on the monitor, `screen`
/// large, `time` seconds after it began, with `config` as the settings are,
/// faded in by `fade`: `held` is the value under the pointer while its
/// slider is held, and `before` what it was before its last change.
pub(super) fn draw(
    scene: &mut Scene,
    pen: &mut Pen,
    [r0, r1]: [Point; 2],
    row: &Row,
    config: &Config,
    screen: (f32, f32),
    time: f32,
    fade: f32,
    held: Option<f32>,
    before: Option<&Value>,
) {
    let Some(demo) = plan(row.path) else {
        return;
    };
    let phase = time.max(0.0) % motion::JOURNEY;
    let pictures = pictures(row, config, screen, held, before);
    let farthest = farthest(row, config, &pictures);
    let (w, h) = (picture_width(r1.x - r0.x), picture_height(r1.x - r0.x));
    let mut bottom = r0.y + LEGEND + h;
    let t = pen.theme.clone();
    let mut said = None;
    for (k, (value, label)) in pictures.iter().enumerate() {
        let (col, line) = ((k % 2) as f32, (k / 2) as f32);
        let x0 = r0.x + col * (w + GAP);
        let x1 = x0 + w;
        let r0 = Point::new(r0.x, r0.y + line * (LEGEND + h + GAP));
        let bottom_here = r0.y + LEGEND + h;
        bottom = bottom.max(bottom_here);
        let bottom = bottom_here;
        scene.push(RoundedRect {
            p0: Point::new(x0, r0.y + LEGEND),
            p1: Point::new(x1, bottom),
            radii: [BEZEL_ROUND; 4],
            color: bezel(&t).alpha(fade),
        });
        let y = r0.y + LEGEND / 2.0 - 2.0;
        let name = t.on_surface.alpha(0.9 * fade);
        pen.write(
            scene,
            label,
            Point::new(x0 + 2.0, y),
            Align::Start,
            12.0,
            name,
        );
        if !matches!(row.control, Control::Presets(_)) {
            let after = x0 + 2.0 + pen.width(label, 12.0) + 8.0;
            let figure = shown(row, screen, config, value);
            let quiet = t.on_surface.alpha(0.55 * fade);
            pen.write(
                scene,
                &figure,
                Point::new(after, y),
                Align::Start,
                12.0,
                quiet,
            );
        }
        let mut c = config.clone();
        (row.set)(&mut c, value);
        // The journey goes down from a bar along the top, wherever the bar
        // is.
        c.bar.orientation = Orientation::Horizontal;
        let mut ctx = Ctx {
            scene: &mut *scene,
            t: t.clone(),
            pen: &mut *pen,
            stage: [
                Point::new(x0 + BEZEL, r0.y + LEGEND + BEZEL),
                Point::new(x1 - BEZEL, bottom - BEZEL),
            ],
            c,
            phase,
            fade,
            said: None,
            farthest,
        };
        demo(&mut ctx);
        said = ctx.said.take().or(said);
    }
    if let Some(said) = said {
        let quiet = t.on_surface.alpha(0.5 * fade);
        let at = Point::new(r0.x + 2.0, bottom + CAPTION / 2.0 + 3.0);
        pen.write(scene, &said, at, Align::Start, SMALL, quiet);
    }
}

/// The pictures of row `row`'s demo, by the value each shows and the name
/// over it: the presets in the order of their buttons, the user's named;
/// any other motion as it is, or before and after a change, while its
/// slider is held and after it is let go.
fn pictures(
    row: &Row,
    config: &Config,
    screen: (f32, f32),
    held: Option<f32>,
    before: Option<&Value>,
) -> Vec<(Value, String)> {
    let current = (row.get)(config);
    if matches!(row.control, Control::Presets(_)) {
        // Before them, the user's own where it is none of them.
        let options = row.control.options();
        let own = !options
            .iter()
            .any(|(_, v)| current == Value::Text((*v).into()));
        let values = (own.then(|| current.clone()).into_iter())
            .chain(options.iter().map(|(_, v)| Value::Text((*v).into())));
        return values
            .map(|v| {
                let name = shown(row, screen, config, &v);
                let label = if v == current {
                    format!("{name} · yours")
                } else {
                    name
                };
                (v, label)
            })
            .collect();
    }
    let after = held.map(Value::Number).or_else(|| {
        before
            .filter(|was| **was != current)
            .map(|_| current.clone())
    });
    match after {
        Some(after) => {
            let was = if held.is_some() {
                current
            } else {
                before.cloned().unwrap_or(current)
            };
            vec![(was, "Before".into()), (after, "After".into())]
        }
        None => vec![(current, "Now".into())],
    }
}

/// How far the farthest of `pictures` pulls its panel off the bar, which
/// each of them has room for, so that they show at one size.
fn farthest(row: &Row, config: &Config, pictures: &[(Value, String)]) -> f32 {
    (pictures.iter())
        .map(|(v, _)| {
            let mut c = config.clone();
            (row.set)(&mut c, v);
            c.animation.detaching.distance
        })
        .fold(0.0, f32::max)
}

type Demo = fn(&mut Ctx);

/// The demos there are: the motions', each the same journey of a panel.
/// The frames a second have none: the journey at fewer frames reads as a
/// slower one, not as a choppier one.
fn plan(path: &str) -> Option<Demo> {
    Some(match path {
        "animation" => motion::feel,
        "animation.wobble.amount" => motion::wobble,
        "animation.detaching.distance" => motion::distance,
        "animation.detaching.pull" => motion::hold,
        "animation.ripples.height" => motion::ripples,
        _ => return None,
    })
}

/// Whether setting `path` has an animation.
pub(super) fn shows(path: &str) -> bool {
    plan(path).is_some()
}

/// `v` as the panel shows it for `row`: a slider's number with its unit, a
/// choice's word, a look's name, on or off.
pub(super) fn shown(row: &Row, screen: (f32, f32), c: &Config, v: &Value) -> String {
    match (row.control, v) {
        (Control::Slider(s), Value::Number(n)) => s.on(screen, c.bar.orientation).show(*n),
        (Control::Picker(kind), Value::Text(t)) => kind.shown(t).into(),
        (_, Value::Bool(on)) => if *on { "On" } else { "Off" }.into(),
        (control, Value::Text(t)) => (control.options().into_iter())
            .find(|(_, v)| v == t)
            .map_or_else(|| t.clone(), |(w, _)| w.into()),
        (_, Value::Number(n)) => format!("{n}"),
        (_, Value::List(items)) => items.join(", "),
        (_, Value::Map(numbers)) => (numbers.iter())
            .map(|(name, n)| format!("{name} {n}"))
            .collect::<Vec<_>>()
            .join(", "),
        (_, Value::Points(points)) => (points.iter())
            .map(|(t, duty)| format!("{t} °C {duty} %"))
            .collect::<Vec<_>>()
            .join(", "),
    }
}
