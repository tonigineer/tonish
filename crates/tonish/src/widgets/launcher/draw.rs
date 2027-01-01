//! Drawing the launcher: its icon, the field, and the rows of the list.

use renderer::{Bitmap, Point, Rgba, RoundedRect, Scene, Shape, Window};

use super::history;
use super::run::Line;
use super::state::{Found, State};
use super::{Launcher, Mode, ROW_TALL, SEPARATOR, SIDE};
use crate::config::{SumShow, WindowMark};
use crate::fonts::{Face, Family};
use crate::icons::symbols::Symbol;
use crate::icons::{self, Icon};
use crate::theme::Theme;
use crate::widgets::icon_badge::hue;
use crate::widgets::{Align, Pen};

/// The line through the name of a row crossed out, as thick as the NZXT
/// panel's through a mode's chip, at the shipped size.
const STRIKE: f32 = 1.0;
/// How far in a window's row starts under its app's.
const INDENT: f32 = 24.0;
/// The badge that marks a window, on an icon as large as a tall row's.
const BADGE: f32 = 15.0;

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

/// What a row says: its name, which may be a command's, or large; what says
/// more of it under it; and where its window is, in a pill at its end.
#[derive(Clone, Copy, Default)]
struct Says<'a> {
    name: &'a str,
    command: bool,
    large: bool,
    about: &'a str,
    place: Option<&'a str>,
}

/// A row's look: its colour where chosen, whether it is chosen and under
/// the pointer, whether it is crossed out, as a command that can't run
/// now, and how far it has faded in.
struct Lit {
    color: Rgba,
    chosen: bool,
    hovered: bool,
    crossed: bool,
    fade: f32,
}

/// What a mode's empty field says after its mark.
fn prompt(mode: Mode) -> &'static str {
    match mode {
        Mode::Apps => "",
        Mode::Run => "a command for bash",
        Mode::Command => "a command for tonish",
        Mode::Sum => "a sum to work out",
        Mode::Windows => "an open window",
    }
}

/// The sign what is typed starts with, where it starts its mode.
fn mark(s: &State) -> Option<&'static str> {
    match s.mode() {
        Mode::Apps => None,
        Mode::Run => Some("!"),
        Mode::Command => Some(":"),
        Mode::Sum => (s.typing.text.first() == Some(&'=')).then_some("="),
        Mode::Windows => Some("@"),
    }
}

/// The font of the text [`Pen::fallback`] gave `fallback` for.
fn face(fallback: &Option<String>) -> Face<'_> {
    (fallback.as_deref()).map_or(Face::Of(Family::Sans), Face::Named)
}

/// As [`Pen::fallback`], for a line of a row, by its letters alone: a title
/// often holds an emoji, whose font has no letters, and would lose the rest
/// of its text for it.
pub(super) fn line_fallback(pen: &mut Pen, line: &str) -> Option<String> {
    let letters: String = line.chars().filter(|c| c.is_alphabetic()).collect();
    pen.fallback(&letters)
}

impl Launcher {
    /// A magnifying glass, centred on `at`.
    pub(super) fn icon(&self, scene: &mut Scene, pen: &Pen, at: Point, color: Rgba) {
        pen.icon(scene, Symbol::Search, at, self.side * self.k, color);
    }

    /// The field, from `x0` to `x1` with its middle at `cy`, `h` high,
    /// opened by `g`, in its mode's colour: its tag at its end, and before
    /// the tag the count of where the row chosen is, while more rows match
    /// than the list shows; the mark the mode starts with, what is typed
    /// with the suggestion faint after it, and the caret, or what is typed
    /// selected in its place.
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
            // As it unrolls from nothing, it is narrower than it is tall.
            radii: [(x1 - x0).min(h) / 2.0; 4],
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
        // The card's field keeps its icon where the bar's has none.
        let t0 = if self.icon || self.inline() {
            let room = (self.side + 10.0) * self.k;
            let icon_at = Point::new(x0 + room / 2.0, cy);
            let rest = pen.icons.rest(t);
            self.icon(scene, pen, icon_at, rest.mix(mc, g));
            x0 + room
        } else {
            x0 + h * 0.45
        };
        let mut t1 = x1 - h * 0.35;
        if t1 <= t0 {
            return;
        }
        let size = self.size * self.k.max(0.8);
        let label = &self.looks[mode as usize].label;
        if !label.is_empty() {
            let small = size * 0.68;
            let w = pen.width(label, small) + 12.0;
            let th = (h - 8.0).clamp(10.0, small * 1.9);
            scene.push(RoundedRect {
                p0: Point::new(t1 - w, cy - th / 2.0),
                p1: Point::new(t1, cy + th / 2.0),
                radii: [th / 2.0; 4],
                color: mc.alpha(0.2 * g),
            });
            let at = Point::new(t1 - w / 2.0, cy);
            pen.write(scene, label, at, Align::Middle, small, mc.alpha(g));
            t1 -= w + 8.0;
        }
        let query = s.typed();
        let wide = pen.width(&query, size);
        // Left out where what is typed would have to scroll for it, which
        // matters more.
        if let Some(count) = s.count() {
            let small = size * 0.77;
            let w = pen.width(&count, small);
            if wide + 4.0 + w + 8.0 <= t1 - t0 {
                let at = Point::new(t1, cy);
                pen.write(scene, &count, at, Align::End, small, mc.alpha(0.5 * g));
                t1 -= w + 8.0;
            }
        }
        let window = Window::new([Point::new(t0, y0), Point::new(t1, y1)]);
        let before = scene.set_window(Some(window));
        let result = self.result(s);
        // What is typed scrolls left once it fills the field, with a sum's
        // result, which has to be seen, as a suggestion doesn't.
        let end = wide + result.as_ref().map_or(0.0, |r| pen.width(r, size));
        let ghost = result.or_else(|| s.suggestion());
        let x = t0 - (end - (t1 - t0 - 4.0)).max(0.0);
        let mut after = x;
        let ch = size * 0.62;
        let ccy = pen.capitals(cy, size);
        let selected = s.typing.selected().is_some();
        // In the mode's colour, as the caret it stands in for.
        if selected {
            scene.push(RoundedRect {
                p0: Point::new(x - 1.0, ccy - ch),
                p1: Point::new(x + wide + 1.0, ccy + ch),
                radii: [3.0; 4],
                color: mc.alpha(0.3 * g),
            });
        }
        let mark = mark(s);
        if let Some(m) = mark {
            pen.write(scene, m, Point::new(x, cy), Align::Start, size, mc.alpha(g));
            after += pen.width(m, size);
        }
        let rest: String = (s.typing.text.iter()).skip(mark.map_or(0, |_| 1)).collect();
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
        if !selected {
            let cx = x + pen.width(&s.typing.before(), size);
            scene.push(RoundedRect {
                p0: Point::new(cx - 0.4, ccy - ch),
                p1: Point::new(cx + 1.0, ccy + ch),
                radii: [0.7; 4],
                color: mc.alpha(g),
            });
        }
        scene.set_window(before);
    }

    /// What the field says after a sum: its result, where the settings show it
    /// there, and that it was copied, where no row has the room to.
    pub(super) fn result(&self, s: &State) -> Option<String> {
        let Some(Found::Sum(result)) = s.found.first() else {
            return None;
        };
        let copied = if s.copied { " · Copied" } else { "" };
        match self.sums.show {
            SumShow::Field => Some(format!(" = {result}{copied}")),
            SumShow::Row if s.copied && !self.descriptions => Some(copied.to_owned()),
            SumShow::Row | SumShow::Large => None,
        }
    }

    /// The rows the list shows on the card `rect`, `hovered` lit as under
    /// the pointer.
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
        let faint = t.on_surface.mix(mc, 0.35);
        let side = self.grown(SIDE);
        let now = history::now();
        let list = p0.y + self.list_top();
        for (k, top, bottom) in self.laid_out(s) {
            let r = [
                Point::new(p0.x + side, list + top + 1.0),
                Point::new(p1.x - side, list + bottom - 1.0),
            ];
            if s.separated(k) {
                // On whole pixels: between two, so thin a line all but
                // vanishes.
                let y = list + top - self.grown(SEPARATOR) / 2.0 - 0.5;
                let y = (y * pen.scale).round() / pen.scale;
                scene.push(RoundedRect {
                    p0: Point::new(r[0].x, y),
                    p1: Point::new(r[1].x, y + 1.0),
                    radii: [0.0; 4],
                    color: t.on_surface.alpha(0.22 * fade),
                });
            }
            let lit = Lit {
                color: mc,
                chosen: k == s.selected,
                hovered: hovered == Some(k),
                crossed: false,
                fade,
            };
            match mode {
                Mode::Apps | Mode::Sum | Mode::Windows => {
                    self.draw_found(scene, pen, s, r, &lit, &s.found[k]);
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
                    let says = Says {
                        name: &cmd,
                        command: true,
                        about: &about,
                        ..Says::default()
                    };
                    self.draw_row(scene, pen, r, &lit, tile, says);
                }
                Mode::Command => {
                    let h = &s.hints[k];
                    let says = h.barred.as_ref().unwrap_or(&h.about);
                    let (tile, about) = match h.used {
                        Some(at) => (
                            Tile::Clock(faint),
                            format!("{} · {says}", history::ago(at, now)),
                        ),
                        None => (Tile::Mark(":", mc), says.clone()),
                    };
                    let lit = Lit {
                        crossed: h.barred.is_some(),
                        ..lit
                    };
                    let says = Says {
                        name: &h.text,
                        command: true,
                        about: &about,
                        ..Says::default()
                    };
                    self.draw_row(scene, pen, r, &lit, tile, says);
                }
            }
        }
    }

    /// The row `r` of an app, a window, a sum or a heading, `found`.
    fn draw_found(
        &self,
        scene: &mut Scene,
        pen: &mut Pen,
        s: &State,
        r: [Point; 2],
        lit: &Lit,
        found: &Found,
    ) {
        let t = pen.theme;
        let icon = |icon, name: &str| {
            if !self.tiles {
                return Tile::Blank;
            }
            let letter = (name.chars().take(1))
                .flat_map(char::to_uppercase)
                .collect();
            Tile::Icon(icon, letter, hue(name))
        };
        match found {
            Found::App(a) => {
                let app = &s.apps[*a];
                let says = Says {
                    name: &app.name,
                    about: &app.about,
                    ..Says::default()
                };
                self.draw_row(scene, pen, r, lit, icon(&app.icon, &app.name), says);
            }
            Found::Window { at, under } => {
                let w = &s.windows[*at];
                let mark = self.windows.mark;
                let place = (mark != WindowMark::Badge).then(|| w.place());
                let (name, about) = w.lines(s.window_line(*under));
                if *under {
                    self.draw_under(scene, pen, r, lit, name, place.as_deref());
                    return;
                }
                let about = match mark {
                    WindowMark::Badge => format!("{about} · workspace {}", w.workspace),
                    _ => about.to_owned(),
                };
                let says = Says {
                    name,
                    about: &about,
                    place: place.as_deref(),
                    ..Says::default()
                };
                self.draw_row(scene, pen, r, lit, icon(&w.icon, &w.name), says);
                if self.tiles && mark != WindowMark::Workspace {
                    self.draw_badge(scene, t, r, lit.fade);
                }
            }
            Found::Sum(_) if self.sums.show == SumShow::Field => {}
            Found::Sum(result) => {
                let typed = s.typed();
                let sum = typed.strip_prefix('=').unwrap_or(&typed).trim();
                let about = match s.copied {
                    true => "Copied".to_owned(),
                    false => format!("{sum} · Enter copies it"),
                };
                let says = Says {
                    name: result,
                    large: self.sums.show == SumShow::Large,
                    about: &about,
                    ..Says::default()
                };
                self.draw_row(scene, pen, r, lit, Tile::Mark("=", lit.color), says);
            }
            Found::Heading(title) => {
                let at = Point::new(r[0].x + self.grown(8.0), (r[0].y + r[1].y) / 2.0);
                let faint = t.on_surface.alpha(0.5 * lit.fade);
                pen.write(scene, title, at, Align::Start, self.grown(10.0), faint);
            }
        }
    }

    /// The short row of a window under its app, within `r`, titled `title`.
    fn draw_under(
        &self,
        scene: &mut Scene,
        pen: &mut Pen,
        [r0, r1]: [Point; 2],
        lit: &Lit,
        title: &str,
        place: Option<&str>,
    ) {
        let r = [Point::new(r0.x + self.grown(INDENT), r0.y), r1];
        self.draw_back(scene, pen.theme, r, lit);
        let mid = (r0.y + r1.y) / 2.0;
        let x = r[0].x + self.grown(10.0);
        let end = self.draw_place(scene, pen, r, place, lit.fade);
        let size = self.grown(11.5);
        let fallback = line_fallback(pen, title);
        let face = face(&fallback);
        let shown = pen.fit_in(face, title, end - x, size);
        let ink = pen.theme.on_surface.alpha(0.92 * lit.fade);
        let at = Point::new(x, mid);
        pen.write_in(face, scene, &shown, at, Align::Start, size, ink);
    }

    /// `place` in a pill at the end of the row `r`. Returns where the row's
    /// text has to end.
    fn draw_place(
        &self,
        scene: &mut Scene,
        pen: &mut Pen,
        [r0, r1]: [Point; 2],
        place: Option<&str>,
        fade: f32,
    ) -> f32 {
        let end = r1.x - self.grown(8.0);
        let Some(place) = place else {
            return end;
        };
        let (mid, size) = ((r0.y + r1.y) / 2.0, self.grown(10.0));
        // A long name is no longer than a third of the row, for the title.
        let fallback = pen.fallback(place);
        let face = face(&fallback);
        let place = pen.fit_in(face, place, (r1.x - r0.x) / 3.0, size);
        let start = end - pen.width_in(face, &place, size) - self.grown(14.0);
        let half = self.grown(8.5);
        let color = pen.theme.primary;
        scene.push(RoundedRect {
            p0: Point::new(start, mid - half),
            p1: Point::new(end, mid + half),
            radii: [half; 4],
            color: color.alpha(0.16 * fade),
        });
        // By the capitals' middle, as on the workspaces' tiles.
        let at = Point::new((start + end) / 2.0, mid - pen.capitals(0.0, size));
        let ink = color.alpha(fade);
        pen.write_in(face, scene, &place, at, Align::Middle, size, ink);
        start - self.grown(8.0)
    }

    /// The badge of a window on the icon of the row `r`: a disc in the accent
    /// with a window in it.
    fn draw_badge(&self, scene: &mut Scene, t: &Theme, r: [Point; 2], fade: f32) {
        let (at, side) = self.tile(r);
        // As the icon is to a tall row's.
        let k = side / self.grown(ROW_TALL - 14.0);
        let v = |v: f32| self.grown(v) * k;
        let c = Point::new(at.x + side - v(3.5), at.y + side - v(3.5));
        let round = |w: f32, h: f32, radius: f32, color: Rgba| RoundedRect {
            p0: Point::new(c.x - w / 2.0, c.y - h / 2.0),
            p1: Point::new(c.x + w / 2.0, c.y + h / 2.0),
            radii: [radius; 4],
            color,
        };
        let ground = t.surface.alpha(fade);
        let (d, rim) = (v(BADGE), v(BADGE + 3.0));
        scene.push(round(rim, rim, rim / 2.0, ground));
        scene.push(round(d, d, d / 2.0, t.primary.alpha(fade)));
        let frame = round(v(8.0), v(7.0), v(1.5), ground);
        scene.push(frame.outline(v(1.2), ground));
        scene.push(RoundedRect {
            p1: Point::new(frame.p1.x, frame.p0.y + v(2.4)),
            radii: [v(1.5), v(1.5), 0.0, 0.0],
            ..frame
        });
    }

    /// What lies behind the row `r`, chosen or under the pointer.
    fn draw_back(&self, scene: &mut Scene, t: &Theme, [p0, p1]: [Point; 2], lit: &Lit) {
        let color = if lit.chosen {
            lit.color.alpha(0.17 * lit.fade)
        } else if lit.hovered {
            t.on_surface.alpha(0.06 * lit.fade)
        } else {
            return;
        };
        scene.push(RoundedRect {
            p0,
            p1,
            radii: [self.grown(10.0); 4],
            color,
        });
    }

    /// Where the tile of the row `r` starts, and how large it is, which a
    /// large row's is no more than a tall one's.
    fn tile(&self, [r0, r1]: [Point; 2]) -> (Point, f32) {
        let row = (r1.y - r0.y + 2.0).min(self.grown(ROW_TALL));
        let size = row - self.grown(14.0);
        let at = Point::new(r0.x + self.grown(6.0), (r0.y + r1.y) / 2.0 - size / 2.0);
        (at, size)
    }

    /// A row of the list, `r`: its tile and what it says, its name half a
    /// pixel smaller for a command than for an app, faint and struck through
    /// where it is crossed out.
    fn draw_row(
        &self,
        scene: &mut Scene,
        pen: &mut Pen,
        r @ [r0, r1]: [Point; 2],
        lit: &Lit,
        tile: Tile,
        says: Says,
    ) {
        let t = pen.theme;
        let fade = lit.fade;
        self.draw_back(scene, t, r, lit);
        let (Point { x: tx, y: ty }, size) = self.tile(r);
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
                pen.write(scene, m, middle, Align::Middle, small, color);
            }
            Some(Tile::Clock(c)) => {
                square(scene, c.alpha(0.12 * fade));
                pen.icon(
                    scene,
                    Symbol::Clock,
                    middle,
                    size * 0.68,
                    c.alpha(0.9 * fade),
                );
            }
            Some(Tile::Blank | Tile::Icon(..)) | None => {}
        }
        let mid = (r0.y + r1.y) / 2.0;
        let room = self.draw_place(scene, pen, r, says.place, fade) - x;
        let (name_size, about_size) = (self.grown(12.0), self.grown(10.0));
        let faint = t.on_surface.alpha(0.5 * fade);
        let ink = if lit.crossed {
            faint
        } else {
            t.on_surface.alpha(0.92 * fade)
        };
        let two = (self.descriptions || says.large) && !says.about.is_empty();
        let (up, down) = if says.large { (9.0, 16.0) } else { (7.0, 8.0) };
        let at = Point::new(x, if two { mid - self.grown(up) } else { mid });
        let size = match says {
            Says { large: true, .. } => self.grown(22.0),
            Says { command: true, .. } => name_size,
            _ => name_size + 0.5,
        };
        let fallback = line_fallback(pen, says.name);
        let name_face = face(&fallback);
        let shown = pen.fit_in(name_face, says.name, room, size);
        pen.write_in(name_face, scene, &shown, at, Align::Start, size, ink);
        // Through the capitals' middle, as the NZXT panel crosses out a
        // mode's chip.
        if lit.crossed {
            let (y, half) = (pen.capitals(at.y, size), self.grown(STRIKE) / 2.0);
            scene.push(RoundedRect {
                p0: Point::new(at.x, y - half),
                p1: Point::new(at.x + pen.width_in(name_face, &shown, size), y + half),
                radii: [half; 4],
                color: ink,
            });
        }
        if two {
            let fallback = line_fallback(pen, says.about);
            let face = face(&fallback);
            let about = pen.fit_in(face, says.about, room, about_size);
            let at = Point::new(x, mid + self.grown(down));
            pen.write_in(face, scene, &about, at, Align::Start, about_size, faint);
        }
    }
}
