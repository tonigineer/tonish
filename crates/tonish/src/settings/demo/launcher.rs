//! The launcher's demo: a small launcher as the example's settings shape
//! it, in the mode its setting belongs to, with a few rows; and for its
//! position, a small monitor with the bar and where the launcher opens.

use renderer::{Circle, Point, Rgba, RoundedRect, Shape};

use super::Ctx;
use crate::config::{self, LauncherPosition};
use crate::looks::mix;
use crate::widgets::Align;

// Each mode's rows, a name and its description.
const APPS: [(&str, &str); 4] = [
    ("TeamSpeak", "Voice chat"),
    ("Telegram", "Messaging"),
    ("Terminal", "A shell in a window"),
    ("Text Editor", "Edit text files"),
];
const RUN: [(&str, &str); 4] = [
    ("ls ~", "Enter runs it on its own"),
    ("ls ~/Downloads", "2 min ago"),
    ("htop", "1 h ago · in a terminal"),
    ("git pull", "yesterday"),
];
const COMMAND: [(&str, &str); 4] = [
    ("theme light", "The scheme's light side"),
    ("theme dark", "The scheme's dark side"),
    ("theme auto", "Light or dark as the desktop prefers"),
    ("hud", "Show or hide the figures"),
];

fn color(ctx: &Ctx, name: &str, own: Rgba) -> Rgba {
    match name {
        "accent" => ctx.t.primary,
        "second" => ctx.t.secondary,
        "alert" => ctx.t.alert,
        hex => config::parse_color(hex).unwrap_or(own),
    }
}

pub(super) fn launcher(ctx: &mut Ctx) {
    if ctx.path.starts_with("launcher.position") {
        return position(ctx);
    }
    ctx.backdrop();
    let l = ctx.c.launcher.clone();
    let path = ctx.path;
    // A mode turned off shows its prefix typed as text that finds no app,
    // as the launcher takes it then.
    let (mode, typed, rows, results) = if path.starts_with("launcher.run") && l.run.enabled {
        (1, "!ls ~", &RUN, l.run.results)
    } else if path.starts_with("launcher.command") && l.command.enabled {
        (2, ":theme", &COMMAND, l.command.results)
    } else if path.starts_with("launcher.run") {
        (0, "!ls ~", &APPS, 0.0)
    } else if path.starts_with("launcher.command") {
        (0, ":theme", &APPS, 0.0)
    } else {
        (0, "te", &APPS, l.apps.results)
    };
    let typed = if path == "launcher.placeholder" {
        ""
    } else {
        typed
    };
    let (label, own) = [
        (&l.apps.label, &l.apps.color),
        (&l.run.label, &l.run.color),
        (&l.command.label, &l.command.color),
    ][mode];
    let mc = color(
        ctx,
        own,
        [ctx.t.primary, ctx.t.alert, ctx.t.secondary][mode],
    )
    .alpha(ctx.fade);
    let history = match path {
        "launcher.run.history" => Some(l.run.history),
        "launcher.command.history" => Some(l.command.history),
        _ => None,
    };
    let (w, _) = ctx.size();
    let [a, _] = ctx.stage;
    let k = (w * 0.9 / l.width).min(1.2);
    let width = l.width * k;
    let x0 = a.x + (w - width) / 2.0;
    let row = if l.descriptions { 30.0 } else { 22.0 } * k.max(0.6);
    let shown = (results as usize).min(4);
    let shown = match history {
        Some(h) => (h as usize).min(3) + 1,
        None => shown,
    };
    let top = a.y + 10.0;
    let field = 26.0 * k.max(0.6);
    let card_h = 10.0 + field + 8.0 + shown as f32 * row + 8.0;
    ctx.push(RoundedRect {
        p0: Point::new(x0, top),
        p1: Point::new(x0 + width, top + card_h),
        radii: [12.0; 4],
        color: ctx.fill(),
    });
    let (f0, f1) = (
        Point::new(x0 + 8.0, top + 8.0),
        Point::new(x0 + width - 8.0, top + 8.0 + field),
    );
    let body = RoundedRect {
        p0: f0,
        p1: f1,
        radii: [field / 2.0; 4],
        color: mc.alpha((l.fill + 0.04) * ctx.fade),
    };
    ctx.push(body);
    if l.border > 0.0 {
        ctx.push(RoundedRect { color: mc, ..body }.outline(l.border * k, mc));
    }
    let cy = (f0.y + f1.y) / 2.0;
    let size = 11.0 * k.max(0.7);
    ctx.push(
        Circle {
            center: Point::new(f0.x + field / 2.0, cy),
            r: field * 0.18,
            color: mc,
        }
        .outline(1.5, mc),
    );
    let tx = f0.x + field;
    let words = if typed.is_empty() {
        l.placeholder.as_str()
    } else {
        typed
    };
    let ink = if typed.is_empty() {
        ctx.ink(0.4)
    } else {
        ctx.ink(0.92)
    };
    ctx.write_inside(words, Point::new(tx, cy), Align::Start, size, ink);
    if !label.is_empty() {
        let small = size * 0.7;
        let lw = ctx.pen.width(label, small) + 12.0;
        let th = field - 8.0;
        ctx.push(RoundedRect {
            p0: Point::new(f1.x - 6.0 - lw, cy - th / 2.0),
            p1: Point::new(f1.x - 6.0, cy + th / 2.0),
            radii: [th / 2.0; 4],
            color: mc.alpha(0.2 * ctx.fade),
        });
        ctx.write_inside(
            label,
            Point::new(f1.x - 6.0 - lw / 2.0, cy),
            Align::Middle,
            small,
            mc,
        );
    }
    for (i, (name, about)) in rows.iter().take(shown).enumerate() {
        let y = top + 10.0 + field + 8.0 + i as f32 * row;
        let (r0, r1) = (
            Point::new(x0 + 8.0, y + 1.0),
            Point::new(x0 + width - 8.0, y + row - 1.0),
        );
        if i == 0 {
            ctx.push(RoundedRect {
                p0: r0,
                p1: r1,
                radii: [8.0; 4],
                color: mc.alpha(0.17 * ctx.fade),
            });
        }
        let tile = row - 8.0;
        let mid = (r0.y + r1.y) / 2.0;
        let past = history.is_some() && i > 0;
        let mark = match (mode, past) {
            (_, true) => "◷",
            (1, _) => "!",
            (2, _) => ":",
            _ => "",
        };
        let x = if l.tiles || mode > 0 {
            let c = if mode == 0 {
                [0xd98c7a, 0x8fb4c9, 0x86bf94, 0xb49ad9].map(|h| Rgba::from_hex(h, 1.0))[i % 4]
            } else {
                mc
            };
            ctx.push(RoundedRect {
                p0: Point::new(r0.x + 4.0, mid - tile / 2.0),
                p1: Point::new(r0.x + 4.0 + tile, mid + tile / 2.0),
                radii: [tile * 0.28; 4],
                color: c.alpha(0.22 * ctx.fade),
            });
            let letter = if mode == 0 { &name[..1] } else { mark };
            let at = Point::new(r0.x + 4.0 + tile / 2.0, mid);
            ctx.write_inside(letter, at, Align::Middle, tile * 0.5, c.alpha(ctx.fade));
            r0.x + 4.0 + tile + 8.0
        } else {
            r0.x + 8.0
        };
        let name_ink = ctx.ink(0.92);
        if l.descriptions {
            ctx.write_inside(
                name,
                Point::new(x, mid - row * 0.18),
                Align::Start,
                size,
                name_ink,
            );
            let faint = ctx.ink(0.5);
            ctx.write_inside(
                about,
                Point::new(x, mid + row * 0.22),
                Align::Start,
                size * 0.8,
                faint,
            );
        } else {
            ctx.write_inside(name, Point::new(x, mid), Align::Start, size, name_ink);
        }
    }
    let said = match path {
        "launcher.width" => format!("{} px long", l.width.round()),
        p if p.ends_with(".results") => format!("{} rows at most", results.round()),
        p if p.ends_with(".history") => match history.unwrap_or(0.0) as usize {
            0 => "nothing kept".into(),
            n => format!("the last {n} kept"),
        },
        p if p.ends_with(".enabled") => {
            if mode == 0 {
                "off: the mark is only text".into()
            } else {
                "on".into()
            }
        }
        _ => String::new(),
    };
    if !said.is_empty() {
        ctx.say(said);
    }
}

fn position(ctx: &mut Ctx) {
    ctx.backdrop();
    let vertical = ctx.path.ends_with("vertical");
    let p = if vertical {
        ctx.c.launcher.position.vertical
    } else {
        ctx.c.launcher.position.horizontal
    };
    let [a, b] = ctx.stage;
    let (w, h) = (b.x - a.x, b.y - a.y);
    let bar = 12.0;
    let surface = ctx.fill();
    let (bar0, bar1) = if vertical {
        (a, Point::new(a.x + bar, b.y))
    } else {
        (a, Point::new(b.x, a.y + bar))
    };
    ctx.push(RoundedRect {
        p0: bar0,
        p1: bar1,
        radii: [0.0; 4],
        color: surface,
    });
    let mc = ctx.mark(1.0);
    let (cw, ch) = (w * 0.42, h * 0.42);
    let card = |x: f32, y: f32| [Point::new(x, y), Point::new(x + cw, y + ch)];
    let middle_x = if vertical {
        a.x + bar + (w - bar - cw) / 2.0
    } else {
        a.x + (w - cw) / 2.0
    };
    let [c0, c1] = match (p, vertical) {
        (LauncherPosition::Bar, false) => {
            let f = [
                Point::new(a.x + 20.0, a.y + 2.0),
                Point::new(a.x + 20.0 + cw, a.y + bar - 2.0),
            ];
            ctx.push(RoundedRect {
                p0: f[0],
                p1: f[1],
                radii: [4.0; 4],
                color: mc.alpha(0.35 * ctx.fade),
            });
            card(a.x + 20.0, a.y + bar)
        }
        (LauncherPosition::Center, _) => card(middle_x, a.y + h * 0.3),
        (_, true) => card(middle_x, a.y),
        (_, false) => card(middle_x, a.y + bar),
    };
    ctx.push(RoundedRect {
        p0: c0,
        p1: c1,
        radii: [8.0; 4],
        color: surface,
    });
    let field = [
        Point::new(c0.x + 6.0, c0.y + 8.0),
        Point::new(c1.x - 6.0, c0.y + 20.0),
    ];
    if !(p == LauncherPosition::Bar && !vertical) {
        ctx.push(RoundedRect {
            p0: field[0],
            p1: field[1],
            radii: [6.0; 4],
            color: mc.alpha(0.35 * ctx.fade),
        });
    }
    let lines = mix(ctx.t.surface, ctx.t.on_surface, 0.25).alpha(ctx.fade);
    for k in 0..3 {
        let y = c0.y + 28.0 + k as f32 * 14.0;
        if y + 8.0 > c1.y {
            break;
        }
        ctx.push(RoundedRect {
            p0: Point::new(c0.x + 8.0, y),
            p1: Point::new(c1.x - 8.0 - k as f32 * 20.0, y + 6.0),
            radii: [3.0; 4],
            color: lines,
        });
    }
    let where_ = match (p, vertical) {
        (LauncherPosition::Bar, false) => "its field along the bar",
        (LauncherPosition::Center, _) => "a card in the middle",
        _ => "a card that drops from the top",
    };
    ctx.say(where_);
}
