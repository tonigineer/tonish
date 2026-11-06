//! The demos of the widgets' settings: the end of the bar close up, drawn
//! by the widgets themselves, zoomed by their [`Fit`], with the traffic's
//! figures made up as the demo goes, and the traffic's panel. The pointer
//! sweeps along the bar where nothing else would move.

use renderer::{Point, RoundedRect, Window};

use super::Ctx;
use super::marks::pointer;
use crate::config::{Config, PingStyle};
use crate::panel::{self, CAPSULE_INSET, Component, END, GAP, Orientation};
use crate::widgets::net::human;
use crate::widgets::net::{Net, Reading};
use crate::widgets::stats::Stats;
use crate::widgets::{Fit, Pen, Widget};

/// The bar's thickness close up, as a share of the stage's height.
const CLOSE: f32 = 0.3;
/// The seconds the made-up traffic starts at, so that the histogram is full
/// from the first frame.
const LATER: f32 = 400.0;

/// What the widgets draw on the bar close up: `names`, from the bar's end
/// as the bar has them, `z` times as large, with the traffic's figures from
/// `reading`. Returns the bar's box and each widget's middle.
fn close_up(ctx: &mut Ctx, names: &[&str], z: f32, reading: &Reading) -> ([Point; 2], Vec<Point>) {
    ctx.backdrop();
    let seconds = LATER + ctx.phase();
    let c = ctx.c.clone();
    let [s0, s1] = ctx.stage;
    let middle = (s0.y + s1.y) / 2.0;
    let t = c.bar.thickness * z;
    let bar = [
        Point::new(s0.x - 20.0, middle - t / 2.0),
        Point::new(s1.x - 12.0, middle + t / 2.0),
    ];
    let before = ctx.scene.set_window(Some(Window::new(ctx.stage)));
    let r = (8.0 * z).min(t / 2.0);
    let fill = ctx.fill();
    ctx.push(RoundedRect {
        p0: bar[0],
        p1: bar[1],
        radii: [0.0, r, r, 0.0],
        color: fill,
    });
    let capsule = c.widgets.capsule;
    let edge = if capsule.show {
        2.0 * (CAPSULE_INSET + capsule.border)
    } else {
        0.0
    };
    let fit = Fit {
        orientation: Orientation::Horizontal,
        room: (c.bar.thickness - edge) * z,
        zoom: z,
    };
    let theme = ctx.t.faded(ctx.fade);
    let mut pen = Pen {
        fonts: &mut *ctx.pen.fonts,
        theme: &theme,
        scale: ctx.pen.scale,
        now: ctx.pen.now,
    };
    let pad = if capsule.show {
        capsule.padding * z
    } else {
        0.0
    };
    let mut x = bar[1].x - END * z;
    let mut middles = Vec::new();
    for name in names.iter().rev() {
        let Some(component) = panel::component(name, &c, fit, pen.fonts) else {
            continue;
        };
        let span = component.length() + 2.0 * pad;
        let at = Point::new(x - span / 2.0, middle);
        if capsule.show {
            let zoomed = crate::config::Capsule {
                border: capsule.border * z,
                radius: capsule.radius * z,
                ..capsule
            };
            let h = (c.bar.thickness - 2.0 * CAPSULE_INSET) * z;
            panel::draw_capsule(ctx.scene, at, (span, h), zoomed, theme.on_surface);
        }
        match &component {
            Component::Net(net) => net.draw_reading(ctx.scene, at, &mut pen, reading),
            Component::Stats(s) => {
                let shares = Stats::shares_of(&s.made_up(seconds));
                s.draw_shares(ctx.scene, at, &mut pen, shares);
            }
            other => other.draw(ctx.scene, at, &mut pen),
        }
        middles.push(at);
        x -= span + GAP * z;
    }
    ctx.scene.set_window(before);
    middles.reverse();
    (bar, middles)
}

/// How large the bar is close up.
fn zoom(ctx: &Ctx) -> f32 {
    CLOSE * ctx.size().1 / ctx.c.bar.thickness.max(1.0)
}

/// The pointer, sweeping along the bar from its end and back.
fn sweep(ctx: &mut Ctx, [b0, b1]: [Point; 2]) {
    let p = (ctx.phase() * 0.6).fract();
    let swing = 1.0 - (2.0 * p - 1.0).abs();
    let x = b1.x - 20.0 - swing * 0.7 * (b1.x - b0.x).min(ctx.size().0);
    pointer(ctx, Point::new(x, (b0.y + b1.y) / 2.0 + 10.0));
}

/// The capsules round the widgets at the bar's end, as they would be with
/// the user's capsules shown, for the settings that shape them.
pub(super) fn capsules(ctx: &mut Ctx) {
    if ctx.path != "widgets.capsule.show" {
        ctx.c.widgets.capsule.show = true;
    }
    let names = end_of(&ctx.c);
    let z = zoom(ctx);
    let reading = Reading::example(
        ctx.c.net.seconds as usize,
        LATER + ctx.phase(),
        ctx.c.net.ping,
    );
    let (bar, _) = close_up(ctx, &names, z, &reading);
    sweep(ctx, bar);
    let cap = ctx.c.widgets.capsule;
    ctx.say(if !cap.show {
        "the widgets on the bar itself".to_owned()
    } else {
        match ctx.path {
            "widgets.capsule.border" if cap.border == 0.0 => "no line round them".into(),
            "widgets.capsule.border" => format!("a line {:.1} px wide round each", cap.border),
            "widgets.capsule.radius" => format!("corners {:.0} px round", cap.radius),
            "widgets.capsule.padding" => {
                format!("{:.0} px either side of each widget", cap.padding)
            }
            _ => "a capsule round each widget".into(),
        }
    });
}

/// The widgets the bar has at its end, or the clock where it has none.
fn end_of(c: &Config) -> Vec<&'static str> {
    let named = |n: &String| {
        crate::widgets::KINDS
            .iter()
            .find(|k| k.name == n)
            .map(|k| k.name)
    };
    let names: Vec<_> = c.widgets.right.iter().filter_map(named).collect();
    if names.is_empty() {
        vec!["clock"]
    } else {
        names
    }
}

/// The switch before the clock, which the pointer comes to.
pub(super) fn switch(ctx: &mut Ctx) {
    // A label shows on a switch that runs something.
    if ctx.path == "switch.label" && ctx.c.switch.command.trim().is_empty() {
        ctx.c.switch.command = "true".into();
    }
    let z = zoom(ctx);
    let (bar, middles) = close_up(ctx, &["switch", "clock"], z, &Reading::default());
    let command = ctx.c.switch.command.trim().to_owned();
    if command.is_empty() {
        sweep(ctx, bar);
        ctx.say("no switch on the bar");
        return;
    }
    // From the right onto the switch, which runs the command at the click.
    let p = ctx.phase();
    let switch = middles[0];
    let come = crate::motion::smoothstep(0.0, 0.8, p);
    // Below the label, which it would hide.
    let at = Point::new(switch.x + 60.0 * (1.0 - come), bar[1].y - 4.0);
    pointer(ctx, at);
    ctx.say(if ctx.path == "switch.label" {
        format!("{} on the bar", ctx.c.switch.label)
    } else {
        format!("a click runs {command} in place of tonish")
    });
}

/// The traffic on the bar close up, its figures made up as the demo goes,
/// with what the setting shapes turned on.
pub(super) fn traffic(ctx: &mut Ctx) {
    let path = ctx.path;
    let n = &mut ctx.c.net;
    match path {
        "net.seconds" | "net.floor" => n.histogram = true,
        "net.font.family" | "net.font.size" | "net.font.weight" => n.rates = true,
        p if p.starts_with("net.ping_") || p.starts_with("net.colors.") => n.ping = true,
        _ => {}
    }
    let net = ctx.c.net.clone();
    let t = LATER + ctx.phase();
    let mut reading = Reading::example(net.seconds as usize, t, net.ping);
    // The rates as often as they are read, and the ping as often as it
    // answers, which their demos show.
    let read = Reading::example(0, (t / net.sample).floor() * net.sample, net.ping);
    (reading.up, reading.down) = (read.up, read.down);
    if path == "net.ping_every" {
        let every = net.ping_every;
        reading.ping = Reading::example(0, (t / every).floor() * every, true).ping;
    }
    let z = 1.4 * zoom(ctx);
    close_up(ctx, &["net"], z, &reading);
    ctx.say(match path {
        "net.histogram" if !net.histogram => "no histogram".into(),
        "net.histogram" | "net.seconds" => {
            format!("the last {} seconds, a column each", net.seconds)
        }
        "net.rates" if !net.rates => "no rates".into(),
        "net.rates" => format!(
            "{} up, {} down",
            human(reading.up, "B/s"),
            human(reading.down, "B/s")
        ),
        "net.sample" => format!("the rates read every {} s", net.sample),
        "net.floor" => format!("no column below {}", human(net.floor, "B/s")),
        "net.ping" if !net.ping => "no ping".into(),
        "net.ping_every" => format!("a ping every {} s", net.ping_every),
        "net.ping_style" => match net.ping_style {
            PingStyle::Below => "a thin bar under the histogram".into(),
            PingStyle::Behind => "an upright bar behind the rates".into(),
            PingStyle::Bars => "a signal's bars after the rates".into(),
        },
        p if p.starts_with("net.ping") || p.starts_with("net.colors.") => {
            "the fuller and the greener, the quicker".into()
        }
        _ => format!("{}, {} px", net.font.family, net.font.size),
    });
}

/// The traffic's panel, as large as the stage has room for, its figures
/// made up as the demo goes.
pub(super) fn traffic_card(ctx: &mut Ctx) {
    ctx.backdrop();
    let c = ctx.c.clone();
    let (w, h) = ctx.size();
    let fit = Fit::new(Orientation::Horizontal, c.bar.thickness);
    // At the shipped size first, which says how large it is there.
    let shipped = Net::new(&c.net, fit, crate::widgets::clock::SHIPPED, ctx.pen.fonts);
    let (cw, ch) = shipped.panel_size();
    let size = crate::widgets::clock::SHIPPED * (0.94 * w / cw).min(0.94 * h / ch);
    let net = Net::new(&c.net, fit, size, ctx.pen.fonts);
    let (cw, ch) = net.panel_size();
    let [s0, s1] = ctx.stage;
    let middle = Point::new((s0.x + s1.x) / 2.0, (s0.y + s1.y) / 2.0);
    let rect = [
        Point::new(middle.x - cw / 2.0, middle.y - ch / 2.0),
        Point::new(middle.x + cw / 2.0, middle.y + ch / 2.0),
    ];
    let fill = ctx.fill();
    ctx.push(RoundedRect {
        p0: rect[0],
        p1: rect[1],
        radii: [8.0; 4],
        color: fill,
    });
    let (_, graph) = net.seconds();
    let reading = Reading::example(graph, LATER + ctx.phase(), c.net.ping);
    let theme = ctx.t.faded(ctx.fade);
    let mut pen = Pen {
        fonts: &mut *ctx.pen.fonts,
        theme: &theme,
        scale: ctx.pen.scale,
        now: ctx.pen.now,
    };
    net.draw_card_reading(ctx.scene, rect, 1.0, &mut pen, &reading);
    ctx.say(match ctx.path {
        "net.graph" => format!("the last {} seconds on the panel", c.net.graph),
        _ => format!("pings {}", c.net.ping_host.trim()),
    });
}

/// The system or the GPU widget on the bar close up, its figures made up
/// as the demo goes.
pub(super) fn stats(ctx: &mut Ctx) {
    let name = if ctx.path.starts_with("gpu.") {
        "gpu"
    } else {
        "system"
    };
    let z = 1.4 * zoom(ctx);
    let (bar, _) = close_up(ctx, &[name], z, &Reading::default());
    sweep(ctx, bar);
    let (s, g) = (&ctx.c.system, &ctx.c.gpu);
    let shown = |on: bool, what: &str| {
        if on {
            format!("{what} on the bar")
        } else {
            format!("no {what} on the bar")
        }
    };
    ctx.say(match ctx.path {
        "system.cpu" => shown(s.cpu, "CPU"),
        "system.memory" => shown(s.memory, "memory"),
        "gpu.usage" => shown(g.usage, "GPU use"),
        _ => shown(g.memory, "GPU memory"),
    });
}

/// The system's or the GPU's panel, as large as the stage lets it be.
pub(super) fn stats_card(ctx: &mut Ctx) {
    ctx.backdrop();
    let c = ctx.c.clone();
    let (w, h) = ctx.size();
    let fit = Fit::new(Orientation::Horizontal, c.bar.thickness);
    let gpu = ctx.path.starts_with("gpu.");
    let make = |size: f32, fonts: &mut crate::fonts::Fonts| {
        if gpu {
            Stats::gpu(&c.gpu, fit, size, fonts)
        } else {
            Stats::system(&c.system, fit, size, fonts)
        }
    };
    // At the shipped size first, which says how large it is there.
    let shipped = make(crate::widgets::clock::SHIPPED, ctx.pen.fonts);
    let t = LATER + ctx.phase();
    let (cw, ch) = shipped.panel_size_of(&shipped.made_up(t));
    let size = crate::widgets::clock::SHIPPED * (0.94 * w / cw).min(0.94 * h / ch);
    let stats = make(size, ctx.pen.fonts);
    let reading = stats.made_up(t);
    let (cw, ch) = stats.panel_size_of(&reading);
    let [s0, s1] = ctx.stage;
    let middle = Point::new((s0.x + s1.x) / 2.0, (s0.y + s1.y) / 2.0);
    let rect = [
        Point::new(middle.x - cw / 2.0, middle.y - ch / 2.0),
        Point::new(middle.x + cw / 2.0, middle.y + ch / 2.0),
    ];
    let fill = ctx.fill();
    ctx.push(RoundedRect {
        p0: rect[0],
        p1: rect[1],
        radii: [8.0; 4],
        color: fill,
    });
    let theme = ctx.t.faded(ctx.fade);
    let mut pen = Pen {
        fonts: &mut *ctx.pen.fonts,
        theme: &theme,
        scale: ctx.pen.scale,
        now: ctx.pen.now,
    };
    stats.draw_card_reading(ctx.scene, rect, 1.0, &mut pen, reading);
    let (graph, sample) = if gpu {
        (c.gpu.graph, c.gpu.sample)
    } else {
        (c.system.graph, c.system.sample)
    };
    ctx.say(match ctx.path {
        "gpu.device" => match c.gpu.device as usize {
            0 => "the first GPU".to_owned(),
            n => format!("GPU number {}", n + 1),
        },
        p if p.ends_with(".sample") => format!("a reading every {sample} s"),
        _ => format!("the last {graph} readings on the panel"),
    });
}
