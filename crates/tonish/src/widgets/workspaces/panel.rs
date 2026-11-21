//! The panel a click on the workspaces opens: every workspace on every
//! monitor with the windows on it, and the special workspaces, as tiles
//! or as a list, each of which a click goes to or shows.

use renderer::{Circle, Point, Rgba, Scene};

use super::super::sheet::{self, HEADER, INSET};
use super::super::{Align, Pen, Pressed, grown};
use super::{Look, ORANGE, Workspaces, face, fill, label, picture, picture_of, ring};
use crate::fonts::Family;
use crate::hyprland::{self, Desktop, short};
use crate::widgets::sound::pictures::Picture;

const LIST_W: f32 = 340.0;
const TILES_W: f32 = 400.0;
const ROW: f32 = 36.0;
const SPECIAL_ROW: f32 = 34.0;
const SECTION: f32 = 24.0;
const TILE: f32 = 62.0;
const SPECIAL_TILE: f32 = 56.0;
const GAP: f32 = 8.0;
const BOTTOM: f32 = 14.0;

/// What a press on a part of the panel does.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Target {
    Go(i64),
    Toggle(String),
}

/// A part of the panel, in the layout at the shipped size from its top
/// left corner.
#[derive(Clone, Debug)]
enum Part {
    /// A monitor's heading, by its name, or the special workspaces'.
    Section(Option<String>),
    Workspace(i64),
    Special(String),
    Rule,
}

struct Placed {
    part: Part,
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
}

impl Workspaces {
    fn g(&self, v: f32) -> f32 {
        grown(self.size, v)
    }

    fn width(&self) -> f32 {
        match self.look {
            Look::List => LIST_W,
            Look::Tiles => TILES_W,
        }
    }

    /// The special workspaces the panel lists: those with windows or that
    /// show, and the empty ones the rules name.
    fn specials(d: &Desktop) -> Vec<String> {
        let mut names: Vec<String> = (d.workspaces.iter())
            .filter(|w| w.special)
            .map(|w| w.name.clone())
            .collect();
        for s in &d.specials {
            if !names.contains(s) {
                names.push(s.clone());
            }
        }
        names.sort_by(|a, b| short(a).cmp(short(b)));
        names
    }

    fn placed(&self, d: &Desktop) -> Vec<Placed> {
        let (left, right) = (INSET, self.width() - INSET);
        let mut out = Vec::new();
        let mut y = HEADER;
        let mut normal: Vec<_> = d.workspaces.iter().filter(|w| !w.special).collect();
        let order = |name: &str| (d.monitors.iter()).position(|m| m.name == name);
        normal.sort_by_key(|w| (order(&w.monitor), w.id));
        let specials = Self::specials(d);
        match self.look {
            Look::List => {
                for w in normal {
                    out.push(Placed {
                        part: Part::Workspace(w.id),
                        x0: left - 8.0,
                        y0: y,
                        x1: right + 8.0,
                        y1: y + ROW,
                    });
                    y += ROW;
                }
                if !specials.is_empty() {
                    y += 4.0;
                    out.push(Placed {
                        part: Part::Rule,
                        x0: left,
                        y0: y,
                        x1: right,
                        y1: y + 1.0,
                    });
                    y += 5.0;
                    for s in specials {
                        out.push(Placed {
                            part: Part::Special(s),
                            x0: left - 8.0,
                            y0: y,
                            x1: right + 8.0,
                            y1: y + SPECIAL_ROW,
                        });
                        y += SPECIAL_ROW;
                    }
                }
            }
            Look::Tiles => {
                let grid =
                    |out: &mut Vec<Placed>, y: &mut f32, parts: Vec<Part>, cols: usize, h: f32| {
                        let w = (right - left - GAP * (cols - 1) as f32) / cols as f32;
                        for (i, part) in parts.into_iter().enumerate() {
                            let (c, r) = ((i % cols) as f32, (i / cols) as f32);
                            let (x0, y0) = (left + c * (w + GAP), *y + r * (h + GAP));
                            out.push(Placed {
                                part,
                                x0,
                                y0,
                                x1: x0 + w,
                                y1: y0 + h,
                            });
                        }
                        *y = out.last().map_or(*y, |p| p.y1) + 10.0;
                    };
                for m in &d.monitors {
                    let mine: Vec<Part> = (normal.iter())
                        .filter(|w| w.monitor == m.name)
                        .map(|w| Part::Workspace(w.id))
                        .collect();
                    if mine.is_empty() {
                        continue;
                    }
                    out.push(Placed {
                        part: Part::Section(Some(m.name.clone())),
                        x0: left,
                        y0: y,
                        x1: right,
                        y1: y + SECTION,
                    });
                    y += SECTION;
                    grid(&mut out, &mut y, mine, 2, TILE);
                }
                if !specials.is_empty() {
                    out.push(Placed {
                        part: Part::Section(None),
                        x0: left,
                        y0: y,
                        x1: right,
                        y1: y + SECTION,
                    });
                    y += SECTION;
                    let parts = specials.into_iter().map(Part::Special).collect();
                    grid(&mut out, &mut y, parts, 3, SPECIAL_TILE);
                }
                y -= 10.0;
            }
        }
        let _ = y;
        out
    }

    fn height(&self, d: &Desktop) -> f32 {
        let placed = self.placed(d);
        placed.iter().map(|p| p.y1).fold(HEADER, f32::max) + BOTTOM
    }

    pub(super) fn panel_size_now(&self) -> (f32, f32) {
        let h = self.desktop().map_or(HEADER + 40.0, |d| self.height(&d));
        (self.g(self.width()), self.g(h))
    }

    pub(super) fn target_at(&self, at: Point, [p0, _]: [Point; 2]) -> Option<Target> {
        let d = self.desktop()?;
        let (x, y) = ((at.x - p0.x) / self.g(1.0), (at.y - p0.y) / self.g(1.0));
        (self.placed(&d).into_iter())
            .find(|p| x >= p.x0 && x <= p.x1 && y >= p.y0 && y <= p.y1)
            .and_then(|p| match p.part {
                Part::Workspace(id) => Some(Target::Go(id)),
                Part::Special(name) => Some(Target::Toggle(name)),
                _ => None,
            })
    }

    pub(super) fn press_panel_at(&self, at: Point, rect: [Point; 2]) -> Pressed {
        match self.target_at(at, rect) {
            Some(Target::Go(id)) => {
                hyprland::go(id);
                Pressed::Close
            }
            Some(Target::Toggle(name)) => {
                hyprland::toggle_special(&name);
                Pressed::Redraw
            }
            None => Pressed::Nothing,
        }
    }

    pub(super) fn draw_panel_now(
        &self,
        scene: &mut Scene,
        [p0, _]: [Point; 2],
        fade: f32,
        pointer: Option<Point>,
        pen: &mut Pen,
    ) {
        let Some(d) = self.desktop() else {
            return;
        };
        let theme = pen.theme;
        let gold = theme.primary.faded(fade);
        let size = self.size;
        let g = |v: f32| grown(size, v);
        let (left, right) = (p0.x + g(INSET), p0.x + g(self.width() - INSET));
        // Without the workspace's own name, which may be in signs the
        // heading's font lacks.
        let normal = d.workspaces.iter().filter(|w| !w.special).count();
        let subtitle = match (d.focused(), Self::specials(&d).len()) {
            (Some(m), _) if !m.name.is_empty() => {
                format!("{normal} workspaces · {} focused", m.name)
            }
            (_, 0) => format!("{normal} workspaces"),
            (_, n) => format!("{normal} workspaces · {n} special"),
        };
        let scale = pen.scale;
        let mark = |scene: &mut Scene, middle: Point, side: f32| {
            let px = (side * 0.62 * scale).round() as usize;
            let pixmap = crate::widgets::sound::pictures::pixmap(Picture::Layers, px, gold);
            let h = side * 0.31;
            let at = Point::new(middle.x - h, middle.y - h);
            scene.push(renderer::Bitmap::new(pixmap, at, scale, 1.0));
        };
        sheet::marked_heading(
            scene,
            pen,
            p0,
            g,
            (left, right),
            mark,
            ("Workspaces", &subtitle),
            theme.primary,
            fade,
        );
        let lit = pointer.and_then(|at| self.target_at(at, [p0, p0]));
        for p in self.placed(&d) {
            let rect = [
                Point::new(p0.x + g(p.x0), p0.y + g(p.y0)),
                Point::new(p0.x + g(p.x1), p0.y + g(p.y1)),
            ];
            match &p.part {
                Part::Rule => fill(scene, rect, 0.0, theme.on_surface.alpha(0.07 * fade)),
                Part::Section(monitor) => self.draw_section(scene, pen, &d, monitor, rect, fade),
                Part::Workspace(id) => {
                    let lit = lit == Some(Target::Go(*id));
                    match self.look {
                        Look::List => self.draw_row(scene, pen, &d, *id, rect, lit, fade),
                        Look::Tiles => self.draw_tile(scene, pen, &d, *id, rect, lit, fade),
                    }
                }
                Part::Special(name) => {
                    let lit = lit == Some(Target::Toggle(name.clone()));
                    match self.look {
                        Look::List => self.draw_special_row(scene, pen, &d, name, rect, lit, fade),
                        Look::Tiles => {
                            self.draw_special_tile(scene, pen, &d, name, rect, lit, fade)
                        }
                    }
                }
            }
        }
    }

    fn draw_section(
        &self,
        scene: &mut Scene,
        pen: &mut Pen,
        d: &Desktop,
        monitor: &Option<String>,
        [a, b]: [Point; 2],
        fade: f32,
    ) {
        let theme = pen.theme;
        let middle = (a.y + b.y) / 2.0;
        let side = self.g(12.0);
        let c = Point::new(a.x + side / 2.0, middle);
        let (pic, color, text) = match monitor {
            Some(name) => {
                let focused = d.focused().is_some_and(|m| &m.name == name);
                let color = if focused {
                    theme.primary
                } else {
                    theme.on_surface.alpha(0.6)
                };
                let text = if focused {
                    format!("{name} · focused")
                } else {
                    name.clone()
                };
                (Picture::Display, color, text)
            }
            None => (
                Picture::Layers,
                Rgba::from_hex(ORANGE, 1.0),
                "Special".to_owned(),
            ),
        };
        picture(scene, pen, pic, c, side, color.faded(fade));
        let size = self.g(10.5);
        let lift = pen.capitals(0.0, size);
        let at = Point::new(a.x + side + self.g(6.0), middle - lift);
        let ink = theme.on_surface.alpha(0.6 * fade);
        pen.write(scene, &text, at, Align::Start, size, ink);
    }

    /// The faces of the first windows on workspace `id`, from `x` along
    /// `y`, each `step` after the last, `side` square.
    #[allow(clippy::too_many_arguments)]
    fn draw_faces(
        &self,
        scene: &mut Scene,
        pen: &mut Pen,
        d: &Desktop,
        id: i64,
        (x, y): (f32, f32),
        side: f32,
        step: f32,
        rim: Rgba,
    ) -> f32 {
        let classes: Vec<String> = (d.clients_on(id))
            .map(|c| super::icon_name(&c.class, c.pid))
            .collect();
        let n = classes.len().min(3);
        for (j, class) in classes.iter().take(3).enumerate() {
            let c = Point::new(x + side / 2.0 + j as f32 * step, y);
            face(scene, pen, class, c, side, (j > 0).then_some(rim));
        }
        if n == 0 {
            0.0
        } else {
            side + (n - 1) as f32 * step
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_row(
        &self,
        scene: &mut Scene,
        pen: &mut Pen,
        d: &Desktop,
        id: i64,
        [a, b]: [Point; 2],
        lit: bool,
        fade: f32,
    ) {
        let Some(w) = d.workspace(id) else {
            return;
        };
        let theme = pen.theme;
        let ink = |x: f32| theme.on_surface.alpha(x * fade);
        let gold = theme.primary;
        let focused = d.focused().is_some_and(|m| m.workspace == id);
        let shown = !focused && d.monitors.iter().any(|m| m.workspace == id);
        let r = self.g(9.0);
        if focused {
            fill(scene, [a, b], r, gold.faded(0.12 * fade));
        } else if lit {
            fill(scene, [a, b], r, ink(0.05));
        }
        let middle = (a.y + b.y) / 2.0;
        let x = a.x + self.g(8.0);
        let side = self.g(22.0);
        let tile = [
            Point::new(x, middle - side / 2.0),
            Point::new(x + side, middle + side / 2.0),
        ];
        let text = if focused {
            fill(scene, tile, self.g(7.0), gold.faded(fade));
            theme.surface.faded(fade)
        } else if shown {
            ring(scene, tile, self.g(7.0), 1.5, gold.faded(0.6 * fade));
            gold.faded(fade)
        } else if w.windows > 0 {
            fill(scene, tile, self.g(7.0), ink(0.06));
            ink(0.9)
        } else {
            ink(0.4)
        };
        label(
            scene,
            pen,
            &w.name,
            Point::new(x + side / 2.0, middle),
            self.g(12.0),
            text,
        );
        let mut tx = x + side + self.g(10.0);
        let rim = theme.surface;
        let faces = self.draw_faces(
            scene,
            pen,
            d,
            id,
            (tx, middle),
            self.g(16.0),
            self.g(9.0),
            rim,
        );
        if faces > 0.0 {
            tx += faces + self.g(8.0);
        }
        let count = if w.windows > 0 {
            w.windows.to_string()
        } else {
            String::new()
        };
        let count_w = pen.width(&count, self.g(10.0));
        let right = b.x - self.g(8.0);
        if !count.is_empty() {
            let size = self.g(10.0);
            let lift = pen.capitals(0.0, size);
            let at = Point::new(right, middle - lift);
            pen.write(scene, &count, at, Align::End, size, ink(0.55));
        }
        if d.urgent(id) {
            scene.push(Circle {
                center: Point::new(right - count_w - self.g(8.0), middle),
                r: self.g(3.0),
                color: Rgba::from_hex(ORANGE, fade),
            });
        }
        let room = right - count_w - self.g(16.0) - tx;
        let title = if w.windows == 0 {
            "empty".to_owned()
        } else if shown || !d.focused().is_some_and(|m| m.name == w.monitor) {
            format!("on {} · {}", w.monitor, w.title)
        } else {
            w.title.clone()
        };
        let size = self.g(11.5);
        let title = pen.fit_in(Family::Sans, &title, room.max(0.0), size);
        let lift = pen.capitals(0.0, size);
        let color = if w.windows == 0 { ink(0.4) } else { ink(0.75) };
        pen.write(
            scene,
            &title,
            Point::new(tx, middle - lift),
            Align::Start,
            size,
            color,
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_special_row(
        &self,
        scene: &mut Scene,
        pen: &mut Pen,
        d: &Desktop,
        name: &str,
        [a, b]: [Point; 2],
        lit: bool,
        fade: f32,
    ) {
        let theme = pen.theme;
        let ink = |x: f32| theme.on_surface.alpha(x * fade);
        let orange = Rgba::from_hex(ORANGE, fade);
        let light = Rgba::from_hex(0xf0a77a, fade);
        let w = d.workspaces.iter().find(|w| w.name == name);
        let windows = w.map_or(0, |w| w.windows);
        let shown = d
            .monitors
            .iter()
            .any(|m| m.special.as_deref() == Some(name));
        if lit {
            fill(scene, [a, b], self.g(9.0), ink(0.05));
        }
        let middle = (a.y + b.y) / 2.0;
        let x = a.x + self.g(8.0);
        let side = self.g(22.0);
        let tile = [
            Point::new(x, middle - side / 2.0),
            Point::new(x + side, middle + side / 2.0),
        ];
        let color = if shown {
            fill(scene, tile, self.g(7.0), orange.faded(0.16));
            light
        } else if windows > 0 {
            fill(scene, tile, self.g(7.0), ink(0.06));
            ink(0.8)
        } else {
            ink(0.4)
        };
        let c = Point::new(x + side / 2.0, middle);
        picture(scene, pen, picture_of(name), c, self.g(13.0), color);
        let size = self.g(12.0);
        let lift = pen.capitals(0.0, size);
        let tx = x + side + self.g(10.0);
        let text_color = if windows > 0 || shown {
            ink(0.9)
        } else {
            ink(0.5)
        };
        pen.write(
            scene,
            short(name),
            Point::new(tx, middle - lift),
            Align::Start,
            size,
            text_color,
        );
        // The button: Show, or Hide while it shows; none for an empty one.
        let right = b.x - self.g(8.0);
        let mut faces_end = right;
        if windows > 0 || shown {
            let word = if shown { "Hide" } else { "Show" };
            let size = self.g(10.5);
            let bw = pen.width(word, size) + self.g(18.0);
            let button = [
                Point::new(right - bw, middle - self.g(10.0)),
                Point::new(right, middle + self.g(10.0)),
            ];
            let (bg, fg) = if shown {
                (orange.faded(0.16), light)
            } else {
                (ink(0.07), ink(0.8))
            };
            fill(scene, button, self.g(7.0), bg);
            let lift = pen.capitals(0.0, size);
            let at = Point::new(right - bw / 2.0, middle - lift);
            pen.write(scene, word, at, Align::Middle, size, fg);
            faces_end = right - bw - self.g(8.0);
        } else {
            let size = self.g(10.0);
            let lift = pen.capitals(0.0, size);
            pen.write(
                scene,
                "empty",
                Point::new(right, middle - lift),
                Align::End,
                size,
                ink(0.45),
            );
        }
        if let Some(w) = w {
            let n = d.clients_on(w.id).count().min(3) as f32;
            if n > 0.0 {
                let (side, step) = (self.g(16.0), self.g(9.0));
                let start = faces_end - side - (n - 1.0) * step;
                self.draw_faces(
                    scene,
                    pen,
                    d,
                    w.id,
                    (start, middle),
                    side,
                    step,
                    theme.surface,
                );
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_tile(
        &self,
        scene: &mut Scene,
        pen: &mut Pen,
        d: &Desktop,
        id: i64,
        rect @ [a, b]: [Point; 2],
        lit: bool,
        fade: f32,
    ) {
        let Some(w) = d.workspace(id) else {
            return;
        };
        let theme = pen.theme;
        let ink = |x: f32| theme.on_surface.alpha(x * fade);
        let gold = theme.primary;
        let focused = d.focused().is_some_and(|m| m.workspace == id);
        let shown = !focused && d.monitors.iter().any(|m| m.workspace == id);
        let r = self.g(10.0);
        fill(scene, rect, r, ink(if lit { 0.08 } else { 0.045 }));
        if focused {
            fill(scene, rect, r, gold.faded(0.14 * fade));
            ring(scene, rect, r, 1.5, gold.faded(0.7 * fade));
        } else if shown {
            ring(scene, rect, r, 1.5, gold.faded(0.45 * fade));
        }
        let (x0, x1) = (a.x + self.g(10.0), b.x - self.g(10.0));
        let top = a.y + self.g(16.0);
        let name_color = if focused || shown {
            gold.faded(fade)
        } else if w.windows > 0 {
            ink(0.95)
        } else {
            ink(0.5)
        };
        let size = self.g(13.0);
        let lift = pen.capitals(0.0, size);
        super::write(
            scene,
            pen,
            &w.name,
            Point::new(x0, top - lift),
            Align::Start,
            size,
            name_color,
        );
        let count = match w.windows {
            0 => "empty".to_owned(),
            1 => "1 window".to_owned(),
            n => format!("{n} windows"),
        };
        let small = self.g(10.0);
        let lift = pen.capitals(0.0, small);
        pen.write(
            scene,
            &count,
            Point::new(x1, top - lift),
            Align::End,
            small,
            ink(0.55),
        );
        if d.urgent(id) {
            let cw = pen.width(&count, small);
            scene.push(Circle {
                center: Point::new(x1 - cw - self.g(8.0), top),
                r: self.g(3.0),
                color: Rgba::from_hex(ORANGE, fade),
            });
        }
        let bottom = b.y - self.g(15.0);
        let rim = theme.surface;
        let faces = self.draw_faces(
            scene,
            pen,
            d,
            id,
            (x0, bottom),
            self.g(16.0),
            self.g(20.0),
            rim,
        );
        let tx = x0 + faces + if faces > 0.0 { self.g(6.0) } else { 0.0 };
        let text = if w.windows == 0 {
            "Nothing open"
        } else {
            w.title.as_str()
        };
        let text = pen.fit_in(Family::Sans, text, (x1 - tx).max(0.0), small);
        pen.write(
            scene,
            &text,
            Point::new(tx, bottom - lift),
            Align::Start,
            small,
            ink(0.55),
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_special_tile(
        &self,
        scene: &mut Scene,
        pen: &mut Pen,
        d: &Desktop,
        name: &str,
        rect @ [a, b]: [Point; 2],
        lit: bool,
        fade: f32,
    ) {
        let theme = pen.theme;
        let ink = |x: f32| theme.on_surface.alpha(x * fade);
        let orange = Rgba::from_hex(ORANGE, fade);
        let w = d.workspaces.iter().find(|w| w.name == name);
        let windows = w.map_or(0, |w| w.windows);
        let shown = d
            .monitors
            .iter()
            .any(|m| m.special.as_deref() == Some(name));
        let r = self.g(10.0);
        if windows == 0 && !shown {
            ring(scene, rect, r, 1.0, ink(if lit { 0.25 } else { 0.12 }));
        } else {
            fill(scene, rect, r, ink(if lit { 0.08 } else { 0.045 }));
        }
        if shown {
            fill(scene, rect, r, orange.faded(0.16));
            ring(scene, rect, r, 1.5, orange.faded(0.7));
        }
        let x0 = a.x + self.g(10.0);
        let top = a.y + self.g(15.0);
        let color = if shown {
            Rgba::from_hex(0xf0a77a, fade)
        } else if windows > 0 {
            ink(0.8)
        } else {
            ink(0.45)
        };
        picture(
            scene,
            pen,
            picture_of(name),
            Point::new(x0 + self.g(6.0), top),
            self.g(12.0),
            color,
        );
        let size = self.g(11.0);
        let lift = pen.capitals(0.0, size);
        let room = b.x - x0 - self.g(28.0);
        let text = pen.fit_in(Family::Sans, short(name), room.max(0.0), size);
        let at = Point::new(x0 + self.g(18.0), top - lift);
        pen.write(scene, &text, at, Align::Start, size, color);
        let bottom = b.y - self.g(14.0);
        match w {
            Some(w) if windows > 0 => {
                let rim = theme.surface;
                self.draw_faces(
                    scene,
                    pen,
                    d,
                    w.id,
                    (x0, bottom),
                    self.g(16.0),
                    self.g(20.0),
                    rim,
                );
            }
            _ => {
                let small = self.g(10.0);
                let lift = pen.capitals(0.0, small);
                pen.write(
                    scene,
                    "empty",
                    Point::new(x0, bottom - lift),
                    Align::Start,
                    small,
                    ink(0.45),
                );
            }
        }
    }
}
