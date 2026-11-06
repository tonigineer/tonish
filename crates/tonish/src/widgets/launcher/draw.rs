//! Drawing the launcher: its icon, the field, and the rows of the list.

use renderer::{Bitmap, Circle, Point, Rgba, RoundedRect, Scene, Shape, Window};

use super::history;
use super::run::Line;
use super::state::State;
use super::{Launcher, Mode, SIDE};
use crate::fonts::Family;
use crate::icons::{self, Icon};
use crate::widgets::{Align, Pen};

/// What stands before a row's name: an app's icon, by its name, with its
/// letter and colour for where its theme has none; an app's letter alone;
/// a mode's mark; a clock for a command used before; or nothing.
enum Tile<'a> {
    Icon(&'a str, String, Rgba),
    Letter(String, Rgba),
    Mark(&'a str, Rgba),
    Clock(Rgba),
    Blank,
}

/// A row's look: its colour where chosen, whether it is chosen and under
/// the pointer, and how far it has faded in.
struct Lit {
    color: Rgba,
    chosen: bool,
    hovered: bool,
    fade: f32,
}

/// A colour of its own for each app's tile, from its name.
fn hue(name: &str) -> Rgba {
    const HUES: [u32; 8] = [
        0xd98c7a, 0xc9a96e, 0x86bf94, 0x8fb4c9, 0xb49ad9, 0xd9b45a, 0x7fc9c0, 0xd97fa8,
    ];
    let h = (name.bytes()).fold(7u32, |h, b| h.wrapping_mul(31).wrapping_add(b as u32));
    Rgba::from_hex(HUES[h as usize % HUES.len()], 1.0)
}

/// What a mode's empty field says after its mark.
fn prompt(mode: Mode) -> &'static str {
    match mode {
        Mode::Apps => "",
        Mode::Run => "a command for bash",
        Mode::Command => "a command for tonish",
    }
}

fn mark(mode: Mode) -> Option<&'static str> {
    match mode {
        Mode::Apps => None,
        Mode::Run => Some("!"),
        Mode::Command => Some(":"),
    }
}

impl Launcher {
    /// A magnifying glass, centred on `at`.
    pub(super) fn icon(&self, scene: &mut Scene, at: Point, color: Rgba) {
        let k = self.k;
        let ring = Point::new(at.x - 1.6 * k, at.y - 1.6 * k);
        let r = 5.6 * k;
        scene.push(
            Circle {
                center: ring,
                r,
                color,
            }
            .outline(1.8 * k, color),
        );
        // The handle, as a stroke of round dots, since there is no line
        // shape to draw it with.
        let d = std::f32::consts::FRAC_1_SQRT_2;
        let n = 8;
        for i in 0..=n {
            let l = r + 0.6 * k + 4.4 * k * i as f32 / n as f32;
            scene.push(Circle {
                center: Point::new(ring.x + d * l, ring.y + d * l),
                r: 1.15 * k,
                color,
            });
        }
    }

    /// The field, from `x0` to `x1` with its middle at `cy`, `h` high,
    /// opened by `g`, in its mode's colour: its tag at its end, the mark
    /// the mode starts with, what is typed with the rest of the row chosen
    /// faint after it, which Tab takes, and the caret.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn draw_field(
        &self,
        scene: &mut Scene,
        pen: &mut Pen,
        s: &State,
        (x0, x1): (f32, f32),
        cy: f32,
        h: f32,
        g: f32,
    ) {
        let t = pen.theme;
        let mode = s.mode();
        let mc = self.color(t, mode);
        let (y0, y1) = (cy - h / 2.0, cy + h / 2.0);
        let body = RoundedRect {
            p0: Point::new(x0, y0),
            p1: Point::new(x1, y1),
            radii: [h / 2.0; 4],
            color: mc.alpha((self.fill + 0.04) * g),
        };
        scene.push(body);
        if self.border > 0.0 {
            let ring = mc.alpha(0.75 * g);
            scene.push(
                RoundedRect {
                    color: ring,
                    ..body
                }
                .outline(self.border, ring),
            );
        }
        let icon_at = Point::new(x0 + self.length / 2.0, cy);
        self.icon(scene, icon_at, mix(t.on_surface, mc, g));
        let (t0, mut t1) = (x0 + self.length, x1 - h * 0.35);
        if t1 <= t0 {
            return;
        }
        let size = self.size * self.k.max(0.8);
        let label = &self.looks[mode as usize].label;
        if !label.is_empty() {
            let small = size * 0.68;
            let w = pen.width_in(Family::Mono, label, small) + 12.0;
            let th = (h - 8.0).clamp(10.0, small * 1.9);
            scene.push(RoundedRect {
                p0: Point::new(t1 - w, cy - th / 2.0),
                p1: Point::new(t1, cy + th / 2.0),
                radii: [th / 2.0; 4],
                color: mc.alpha(0.2 * g),
            });
            let at = Point::new(t1 - w / 2.0, cy);
            pen.write_in(
                Family::Mono,
                scene,
                label,
                at,
                Align::Middle,
                small,
                mc.alpha(g),
            );
            t1 -= w + 8.0;
        }
        let window = Window::new([Point::new(t0, y0), Point::new(t1, y1)]);
        let before = scene.set_window(Some(window));
        let query = s.typed();
        let n = s.query.len();
        // The rest of the row chosen, where it goes on from what is typed.
        let ghost = (s.caret == n)
            .then(|| s.completion(s.selected))
            .flatten()
            .filter(|c| {
                c.chars().count() > n
                    && (c.chars().zip(query.chars()))
                        .all(|(a, b)| a.to_lowercase().eq(b.to_lowercase()))
            })
            .map(|c| c.chars().skip(n).collect::<String>());
        let wide = pen.width(&query, size);
        // What is typed scrolls left once it fills the field.
        let x = t0 - (wide - (t1 - t0 - 4.0)).max(0.0);
        let mut after = x;
        if let Some(m) = mark(mode) {
            pen.write(scene, m, Point::new(x, cy), Align::Start, size, mc.alpha(g));
            after += pen.width(m, size);
        }
        let rest: String = s.query.iter().skip(mark(mode).map_or(0, |_| 1)).collect();
        if rest.is_empty() && ghost.is_none() {
            let words = match mode {
                Mode::Apps => self.placeholder.as_str(),
                mode => prompt(mode),
            };
            let faint = t.on_surface.alpha(0.4 * g);
            pen.write(
                scene,
                words,
                Point::new(after + 3.0, cy),
                Align::Start,
                size,
                faint,
            );
        } else {
            let ink = t.on_surface.alpha(g);
            pen.write(scene, &rest, Point::new(after, cy), Align::Start, size, ink);
        }
        if let Some(ghost) = ghost {
            let at = Point::new(x + wide, cy);
            pen.write(scene, &ghost, at, Align::Start, size, mc.alpha(0.5 * g));
        }
        let to_caret: String = s.query[..s.caret].iter().collect();
        let cx = x + pen.width(&to_caret, size);
        let ch = size * 0.62;
        let ccy = pen.capitals(cy, size);
        scene.push(RoundedRect {
            p0: Point::new(cx - 0.4, ccy - ch),
            p1: Point::new(cx + 1.0, ccy + ch),
            radii: [0.7; 4],
            color: mc.alpha(g),
        });
        scene.set_window(before);
    }

    /// Every row of the list on the card `rect`, `hovered` lit as under the
    /// pointer.
    pub(super) fn draw_rows(
        &self,
        scene: &mut Scene,
        pen: &mut Pen,
        s: &State,
        [p0, p1]: [Point; 2],
        hovered: Option<usize>,
        fade: f32,
    ) {
        let t = pen.theme;
        let mode = s.mode();
        let mc = self.color(t, mode);
        let faint = mix(t.on_surface, mc, 0.35);
        let (row, top, side) = (self.row(), self.list_top(), self.grown(SIDE));
        let now = history::now();
        for k in 0..s.rows() {
            let y = p0.y + top + k as f32 * row;
            let r = [
                Point::new(p0.x + side, y + 1.0),
                Point::new(p1.x - side, y + row - 1.0),
            ];
            let lit = Lit {
                color: mc,
                chosen: k == s.selected,
                hovered: hovered == Some(k),
                fade,
            };
            match mode {
                Mode::Apps => {
                    let app = &s.apps[s.matches[k]];
                    let tile = if self.tiles {
                        let letter = (app.name.chars().take(1))
                            .flat_map(char::to_uppercase)
                            .collect();
                        Tile::Icon(&app.icon, letter, hue(&app.name))
                    } else {
                        Tile::Blank
                    };
                    let name = (app.name.as_str(), false);
                    self.draw_row(scene, pen, r, &lit, tile, name, &app.about);
                }
                Mode::Run => {
                    let line = &s.lines[k];
                    let Some((cmd, terminal)) = s.line_command(line) else {
                        continue;
                    };
                    let (tile, about) = match line {
                        Line::Typed(_) => (
                            Tile::Mark("!", mc),
                            "Enter runs it on its own · Shift+Enter in a terminal".to_owned(),
                        ),
                        Line::Past(i) => {
                            let when = (s.history.get(*i))
                                .map_or(String::new(), |p| history::ago(p.at, now));
                            let about = if terminal {
                                format!("{when} · in a terminal")
                            } else {
                                when
                            };
                            (Tile::Clock(faint), about)
                        }
                    };
                    self.draw_row(scene, pen, r, &lit, tile, (&cmd, true), &about);
                }
                Mode::Command => {
                    let h = &s.hints[k];
                    let (tile, about) = match h.used {
                        Some(at) => (
                            Tile::Clock(faint),
                            format!("{} · {}", history::ago(at, now), h.about),
                        ),
                        None => (Tile::Mark(":", mc), h.about.clone()),
                    };
                    self.draw_row(scene, pen, r, &lit, tile, (&h.text, true), &about);
                }
            }
        }
    }

    /// A row of the list, `r`: its tile, its name, monospaced for a
    /// command, and what says more of it under it.
    #[allow(clippy::too_many_arguments)]
    fn draw_row(
        &self,
        scene: &mut Scene,
        pen: &mut Pen,
        [r0, r1]: [Point; 2],
        lit: &Lit,
        tile: Tile,
        (name, mono): (&str, bool),
        about: &str,
    ) {
        let t = pen.theme;
        let fade = lit.fade;
        let back = if lit.chosen {
            Some(lit.color.alpha(0.17 * fade))
        } else if lit.hovered {
            Some(t.on_surface.alpha(0.06 * fade))
        } else {
            None
        };
        if let Some(color) = back {
            scene.push(RoundedRect {
                p0: r0,
                p1: r1,
                radii: [self.grown(10.0); 4],
                color,
            });
        }
        let row = r1.y - r0.y + 2.0;
        let size = row - self.grown(14.0);
        let (tx, ty) = (r0.x + self.grown(6.0), (r0.y + r1.y) / 2.0 - size / 2.0);
        let middle = Point::new(tx + size / 2.0, ty + size / 2.0);
        let square = |scene: &mut Scene, color: Rgba| {
            scene.push(RoundedRect {
                p0: Point::new(tx, ty),
                p1: Point::new(tx + size, ty + size),
                radii: [size * 0.28; 4],
                color,
            })
        };
        // The icon, drawn at the tile's size in the surface's pixels, or its
        // letter where no theme has it.
        let tile = match tile {
            Tile::Icon(icon, letter, c) => {
                let px = (size * pen.scale).round().max(1.0) as u32;
                match icons::icon(icon, px) {
                    Icon::Ready(pixmap) => {
                        scene.push(Bitmap::new(pixmap, Point::new(tx, ty), pen.scale, fade));
                        None
                    }
                    // A faint tile where the icon will be, rather than its
                    // letter, which would jump to the icon a moment later.
                    Icon::Coming => {
                        square(scene, t.on_surface.alpha(0.06 * fade));
                        None
                    }
                    Icon::Missing => Some(Tile::Letter(letter, c)),
                }
            }
            tile => Some(tile),
        };
        let x = match tile {
            Some(Tile::Blank) => r0.x + self.grown(12.0),
            _ => tx + size + self.grown(10.0),
        };
        match tile {
            Some(Tile::Letter(letter, c)) => {
                square(scene, c.alpha(0.22 * fade));
                pen.text(scene, &letter, middle, size * 0.5, c.alpha(fade));
            }
            Some(Tile::Mark(m, c)) => {
                square(scene, c.alpha(0.22 * fade));
                let color = c.alpha(fade);
                let small = size * 0.55;
                pen.write_in(Family::Mono, scene, m, middle, Align::Middle, small, color);
            }
            Some(Tile::Clock(c)) => {
                square(scene, c.alpha(0.12 * fade));
                clock(scene, middle, size * 0.26, c.alpha(0.9 * fade));
            }
            Some(Tile::Blank | Tile::Icon(..)) | None => {}
        }
        let mid = (r0.y + r1.y) / 2.0;
        let room = r1.x - x - self.grown(8.0);
        let (name_size, about_size) = (self.grown(12.0), self.grown(10.0));
        let ink = t.on_surface.alpha(0.92 * fade);
        let two = self.descriptions && !about.is_empty();
        let at = Point::new(x, if two { mid - self.grown(7.0) } else { mid });
        if mono {
            let shown = pen.fit_in(Family::Mono, name, room, name_size);
            pen.write_in(
                Family::Mono,
                scene,
                &shown,
                at,
                Align::Start,
                name_size,
                ink,
            );
        } else {
            let size = name_size + 0.5;
            let shown = pen.fit_in(Family::Sans, name, room, size);
            pen.write(scene, &shown, at, Align::Start, size, ink);
        }
        if two {
            let about = pen.fit_in(Family::Sans, about, room, about_size);
            let at = Point::new(x, mid + self.grown(8.0));
            let color = t.on_surface.alpha(0.5 * fade);
            pen.write(scene, &about, at, Align::Start, about_size, color);
        }
    }
}

/// A clock's face, its hands at ten past twelve, for a command used before.
fn clock(scene: &mut Scene, center: Point, r: f32, color: Rgba) {
    scene.push(Circle { center, r, color }.outline(r * 0.22, color));
    let w = r * 0.2;
    scene.push(RoundedRect {
        p0: Point::new(center.x - w / 2.0, center.y - r * 0.62),
        p1: Point::new(center.x + w / 2.0, center.y + w / 2.0),
        radii: [w / 2.0; 4],
        color,
    });
    scene.push(RoundedRect {
        p0: Point::new(center.x - w / 2.0, center.y - w / 2.0),
        p1: Point::new(center.x + r * 0.5, center.y + w / 2.0),
        radii: [w / 2.0; 4],
        color,
    });
}

fn mix(a: Rgba, b: Rgba, t: f32) -> Rgba {
    let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Rgba::from_rgb(m(a.r, b.r), m(a.g, b.g), m(a.b, b.b), 1.0)
}
