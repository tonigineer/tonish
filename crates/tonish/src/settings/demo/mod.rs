//! The animations beside a setting while the settings fill the monitor, one
//! for each setting, as gineer's settings have them. Each goes through
//! examples of its setting's value, whatever the setting is now, so that
//! what the value changes shows as it changes: a size glides from its least
//! to its most and back, resting on the user's; a motion runs once for a
//! low value, the user's and a high one; a choice shows each option in turn.
//!
//! The pictures are drawn with the shell's own shapes and sums, the corners
//! of [`hang`](crate::hang) and the renderer's liquid, the neck and the
//! waves of [`liquid`](crate::liquid), so that they look and move as the bar
//! and the panels do. Each of their shapes has a form the GPU draws, since
//! they change in every frame. `clip.rs` cuts the pictures of the monitor
//! to the stage, since the renderer clips none of those shapes.

mod clip;
mod controls;
mod examples;
mod launcher;
mod look;
mod marks;
mod monitor;
mod motion;
mod shape;
#[cfg(test)]
mod tests;
mod time;
mod widgets;

use renderer::{Point, Rect, Rgba, RoundedRect, Scene, Shape};

use super::pages::{Control, MIXED, Row};
use crate::changes::Value;
use crate::config::Config;
use crate::hang::Edges;
use crate::looks::{Ink, Look};
use crate::panel::Orientation;
use crate::theme::Theme;
use crate::widgets::{Align, Pen, clock};
use clip::contains_box;
use examples::{Examples, Moment, Style};

/// The strip over the picture, with the value it shows, the one under it,
/// with what the value does, and the bezel round the picture.
const LEGEND: f32 = 22.0;
const CAPTION: f32 = 20.0;
const BEZEL: f32 = 6.0;

/// How high a demo `width` wide is, its picture shaped as the monitor
/// `screen` large is.
pub(super) fn height(width: f32, (sw, sh): (f32, f32)) -> f32 {
    LEGEND + CAPTION + 2.0 * BEZEL + (width - 2.0 * BEZEL) * sh / sw.max(1.0)
}

const SMALL: f32 = 10.5;

/// A demo being drawn: the settings with the value it shows now, the
/// picture's box on the monitor, between the legend and the caption, and
/// what the caption says the value does.
struct Ctx<'a, 'b> {
    scene: &'a mut Scene,
    pen: &'a mut Pen<'b>,
    t: Theme,
    path: &'static str,
    stage: [Point; 2],
    c: Config,
    /// The monitor in the pixels of `c`'s scale.
    screen: (f32, f32),
    /// How many of the panel's pixels one of the picture's takes: `c`'s
    /// scale over the one the panel is drawn at, which only the scale's own
    /// demo changes.
    grown: f32,
    at: Moment,
    fade: f32,
    said: Option<String>,
    /// How far the windows of [`shot`](monitor::shot) are moved, on the
    /// monitor.
    windows: (f32, f32),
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

    fn edges(&self, e: Edges) -> Edges {
        Edges {
            radii: e.radii.map(|r| r * self.s),
            inverse_radius: e.inverse_radius * self.s,
            border: e.border * self.s,
        }
    }
}

impl Ctx<'_, '_> {
    /// Runs `draw` with the scene and a pen in the demo's colours faded in
    /// as the demo is, as a widget draws itself in a demo.
    fn with_pen<R>(&mut self, draw: impl FnOnce(&mut Scene, &mut Pen) -> R) -> R {
        let theme = self.t.faded(self.fade);
        let mut pen = Pen {
            fonts: &mut *self.pen.fonts,
            theme: &theme,
            scale: self.pen.scale,
            now: self.pen.now,
        };
        draw(self.scene, &mut pen)
    }

    fn size(&self) -> (f32, f32) {
        let [a, b] = self.stage;
        (b.x - a.x, b.y - a.y)
    }

    fn number(&self) -> f32 {
        self.at.value.number()
    }

    fn phase(&self) -> f32 {
        self.at.phase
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

    /// The desk over the whole stage, for a picture that is not of the
    /// monitor.
    fn backdrop(&mut self) {
        let [a, b] = self.stage;
        let color = self.desk();
        self.rect((a.x, a.y), (b.x, b.y), color);
    }

    /// Opaque, so that what is drawn over it looks as it does on the
    /// monitor, not through it.
    fn desk(&self) -> Rgba {
        self.t.surface.mix(self.t.on_surface, 0.13).alpha(self.fade)
    }

    fn window(&self) -> Rgba {
        self.t.surface.mix(self.t.on_surface, 0.2).alpha(self.fade)
    }

    fn fill(&self) -> Rgba {
        self.t.surface.alpha(self.fade)
    }

    fn line(&self) -> Rgba {
        self.t.outline.alpha(self.fade)
    }

    fn mark(&self, a: f32) -> Rgba {
        self.t.primary.alpha(a * self.fade)
    }

    fn ink(&self, a: f32) -> Rgba {
        self.t.on_surface.alpha(a * self.fade)
    }

    /// `c` at its own opacity, faded.
    fn faded(&self, c: Rgba) -> Rgba {
        Ink::new(&self.t, self.fade).at(c, 1.0)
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

    /// For what is on a panel rather than on the monitor: the panel's own
    /// colour.
    fn ground(&mut self) {
        let [a, b] = self.stage;
        let color = self.fill();
        self.push(RoundedRect {
            p0: a,
            p1: b,
            radii: [4.0; 4],
            color,
        });
    }

    /// The time as the clock shows it in `format`, running fast in the
    /// clock's own demo.
    fn clock(&self, format: &str) -> String {
        // An hour a tenth of a second, so that the hours pass through the
        // morning and the evening.
        let minutes = if self.path.starts_with("clock.") || self.path.starts_with("font.") {
            (self.phase() * 600.0) as i64
        } else {
            0
        };
        let now = self.pen.now;
        let shown =
            (now.checked_add(jiff::Span::new().minutes(minutes))).unwrap_or_else(|_| now.clone());
        clock::render(format, &shown).unwrap_or_default()
    }

    fn write(&mut self, text: &str, at: Point, align: Align, size: f32, color: Rgba) {
        self.pen.write(self.scene, text, at, align, size, color);
    }

    /// As [`Ctx::write`], where all of the text lies on the stage, since
    /// nothing cuts text to it.
    fn write_inside(&mut self, text: &str, at: Point, align: Align, size: f32, color: Rgba) {
        let w = self.pen.width(text, size);
        let (x0, x1) = match align {
            Align::Start => (at.x, at.x + w),
            Align::Middle => (at.x - w / 2.0, at.x + w / 2.0),
            Align::End => (at.x - w, at.x),
        };
        let box_ = [Point::new(x0, at.y - size), Point::new(x1, at.y + size)];
        if contains_box(self.stage, box_) {
            self.write(text, at, align, size, color);
        }
    }
}

/// Setting `row`'s demo in the box `[r0, r1]` on the monitor, `screen`
/// large, `time` seconds after it began, with `config` as the settings are,
/// faded in by `fade`, and `held` while its slider is.
pub(super) fn draw(
    scene: &mut Scene,
    pen: &mut Pen,
    [r0, r1]: [Point; 2],
    row: &Row,
    config: &Config,
    screen: (f32, f32),
    time: f32,
    fade: f32,
    held: bool,
) {
    let Some((style, demo)) = plan(row.path) else {
        return;
    };
    let examples = Examples::new(row, config, screen, style);
    let at = if held {
        examples.holding(time)
    } else {
        examples.at(time)
    };
    let mut c = config.clone();
    (row.set)(&mut c, &at.value);
    let grown = c.scale / config.scale;
    // A bar down the side shows what the others change as well as one
    // along the top, which every other picture has.
    if !matches!(row.path, "bar.orientation" | "bar.length") {
        c.bar.orientation = Orientation::Horizontal;
    }
    // A bezel round the picture, as round a monitor, which sets the bar and
    // the panels, in the colour of the card the settings are on, apart from
    // that card.
    let t = pen.theme.clone();
    let bottom = r1.y - CAPTION;
    scene.push(RoundedRect {
        p0: Point::new(r0.x, r0.y + LEGEND),
        p1: Point::new(r1.x, bottom),
        radii: [10.0; 4],
        color: t.surface.mix(t.on_surface, 0.06).alpha(fade),
    });
    let mut ctx = Ctx {
        scene,
        t,
        pen,
        path: row.path,
        stage: [
            Point::new(r0.x + BEZEL, r0.y + LEGEND + BEZEL),
            Point::new(r1.x - BEZEL, bottom - BEZEL),
        ],
        c,
        screen: (screen.0 / grown, screen.1 / grown),
        grown,
        at,
        fade,
        said: None,
        windows: (0.0, 0.0),
    };
    // In the font the example has, and after it in the panel's again.
    ctx.pen.fonts.choose(&ctx.c.font);
    demo(&mut ctx);
    ctx.pen.fonts.choose(&config.font);
    legend(&mut ctx, [r0, Point::new(r1.x, r0.y + LEGEND)], row);
    if let Some(said) = ctx.said.take() {
        let quiet = ctx.ink(0.5);
        let at = Point::new(r0.x + 2.0, bottom + CAPTION / 2.0 + 1.0);
        ctx.write(&said, at, Align::Start, SMALL, quiet);
    }
}

type Demo = fn(&mut Ctx);

/// How each setting's demo goes through its examples, and what draws it.
fn plan(path: &str) -> Option<(Style, Demo)> {
    use Style::{Glide, Loops};
    Some(match path {
        "bar.orientation" => (Loops(2.2), shape::orientation),
        "bar.thickness" => (Glide, shape::thickness),
        "bar.length" => (Glide, shape::length),
        "bar.gap" => (Glide, shape::gap),
        "bar.radius" => (Glide, shape::bar_radius),
        "bar.inverse_radius" => (Glide, shape::bar_inverse_radius),
        "panel.radius" => (Glide, shape::panel_radius),
        "panel.inverse_radius" => (Glide, shape::panel_inverse_radius),
        "border" => (Glide, shape::border),
        "frame.width" => (Glide, shape::frame_width),
        "frame.inverse_radius" => (Glide, shape::frame_inverse_radius),
        "corners.radius" => (Glide, shape::corners),
        "corners.color" => (Loops(1.4), shape::corner_color),
        "animation" => (Loops(3.2), motion::feel),
        "animation.max_fps" => (Loops(3.2), motion::fps),
        "animation.wobble.amount" => (Loops(2.4), motion::wobble),
        "animation.detaching.distance" => (Loops(3.6), motion::distance),
        "animation.detaching.pull" => (Loops(3.2), motion::hold),
        "animation.ripples.height" => (Loops(2.6), motion::ripples),
        "controls" => (Loops(1.8), controls::family),
        "controls.slider" => (Loops(1.8), controls::slider),
        "controls.toggle" => (Loops(1.8), controls::toggle),
        "controls.choice" => (Loops(1.8), controls::choice),
        "scale" => (Glide, time::scale),
        "font.family" => (Loops(1.8), time::font),
        "font.size" => (Glide, time::font),
        "font.weight" => (Glide, time::font),
        "clock.format" => (Loops(1.8), time::clock),
        "clock.panel" => (Loops(2.0), time::clock_panel),
        "clock.hover" => (Loops(2.4), time::clock_hover),
        "hud.show" => (Loops(1.8), time::hud),
        "widgets.capsule.show" => (Loops(1.8), widgets::capsules),
        "widgets.capsule.border" | "widgets.capsule.radius" | "widgets.capsule.padding" => {
            (Glide, widgets::capsules)
        }
        "switch.command" => (Loops(2.0), widgets::switch),
        "switch.label" => (Loops(1.8), widgets::switch),
        "net.graph" => (Glide, widgets::traffic_card),
        "net.ping_host" => (Loops(2.0), widgets::traffic_card),
        "net.seconds" | "net.sample" | "net.floor" | "net.ping_every" | "net.font.size"
        | "net.font.weight" => (Glide, widgets::traffic),
        "net.histogram" | "net.rates" | "net.ping" | "net.ping_style" | "net.font.family" => {
            (Loops(2.4), widgets::traffic)
        }
        p if p.starts_with("net.colors.") => (Loops(2.4), widgets::traffic),
        "system.cpu" | "system.memory" | "gpu.usage" | "gpu.memory" | "system.label"
        | "system.meter" | "system.values" | "gpu.label" | "gpu.meter" | "gpu.values" => {
            (Loops(1.8), widgets::stats)
        }
        "system.meter_length" | "system.alert" | "gpu.meter_length" | "gpu.alert" => {
            (Glide, widgets::stats)
        }
        "system.duration" | "system.sample" | "gpu.duration" | "gpu.sample" | "gpu.device" => {
            (Glide, widgets::stats_card)
        }
        "theme.mode" | "theme.scheme" => (Loops(1.8), look::scheme),
        "launcher.width" | "launcher.border" | "launcher.fill" => (Glide, launcher::launcher),
        p if p.ends_with(".results") || p.ends_with(".history") => (Glide, launcher::launcher),
        p if p.starts_with("launcher.")
            && p != "launcher.run.terminal"
            && p != "launcher.capsule" =>
        {
            (Loops(1.8), launcher::launcher)
        }
        _ => return None,
    })
}

/// Over the picture: the value shown, and "yours" while it is the user's.
fn legend(ctx: &mut Ctx, [r0, r1]: [Point; 2], row: &Row) {
    let y = (r0.y + r1.y) / 2.0 - 2.0;
    let x = r0.x + 2.0;
    let value = shown(row, ctx.screen, &ctx.c, &ctx.at.value);
    let ink = ctx.ink(0.9);
    ctx.write(&value, Point::new(x, y), Align::Start, 12.0, ink);
    if ctx.at.yours {
        let after = x + ctx.pen.width(&value, 12.0) + 8.0;
        let mark = ctx.mark(1.0);
        ctx.write("yours", Point::new(after, y), Align::Start, SMALL, mark);
    }
}

/// `v` as the panel shows it for `row`: a slider's number with its unit, a
/// choice's word, a look's name, on or off.
pub(super) fn shown(row: &Row, screen: (f32, f32), c: &Config, v: &Value) -> String {
    match (row.control, v) {
        (Control::Slider(s), Value::Number(n)) => s.on(screen, c.bar.orientation).show(*n),
        (Control::Picker(_), Value::Text(t)) => {
            Look::from_value(t).map_or(MIXED, Look::name).into()
        }
        (_, Value::Bool(on)) => if *on { "On" } else { "Off" }.into(),
        (control, Value::Text(t)) => (control.options().into_iter())
            .find(|(_, v)| v == t)
            .map_or_else(|| t.clone(), |(w, _)| w.into()),
        (_, Value::Number(n)) => format!("{n}"),
        (_, Value::List(items)) => items.join(", "),
    }
}
