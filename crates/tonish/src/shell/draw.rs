use std::time::Instant;

use engine::{On, OutputId, Paint, SurfaceId};
use jiff::Zoned;
use renderer::{Point, Scene};
use tracing::debug;

use super::{Content, HANDING_BACK, Piece, Shell};
use crate::frame::{self, Tile};
use crate::liquid;
use crate::widgets::{Pen, launcher};

impl Shell {
    pub(super) fn draw_surface(&mut self, out: OutputId, surface: SurfaceId, paint: &mut Paint) {
        let Some(monitor) = self.monitors.get(&out) else {
            return;
        };
        launcher::drawing_on(out);
        self.fonts.choose(&monitor.config.font);
        let screen = &monitor.screen;
        let size = monitor.size();
        if let Some(piece) = screen.pieces(size).get(surface.0) {
            let layout = screen.layout(size);
            let frame = |scene: &mut Scene, tiles: &[Tile], origin: Point| {
                if let (Some(l), Some(f)) = (&layout, &screen.frame) {
                    frame::draw(scene, &l.rim, tiles, origin, f, &self.theme);
                }
            };
            match piece {
                Piece::Tile(tile) => frame(paint.scene, &[*tile], tile.rect[0]),
                Piece::Panel(_) if self.carried(out, surface) => {}
                Piece::Panel(p) => {
                    if let Some(l) = &layout {
                        let (x, y) = p.origin(size);
                        frame(paint.scene, &l.bar, Point::new(x, y));
                    }
                    let now = Zoned::now();
                    let mut pen = Pen {
                        fonts: &mut self.fonts,
                        theme: &self.theme,
                        scale: paint.scale,
                        now: &now,
                    };
                    p.draw(paint.scene, paint.size, &mut pen);
                }
                Piece::Room(..) => {}
                Piece::Corner(toward, c) => {
                    let color = self.theme.or_surface(c.color);
                    frame::corner(paint.scene, *toward, paint.size.0, color);
                }
            }
        } else if self.is_hud(On::Surface(out, surface)) {
            let output = monitor.output.clone();
            self.hud.draw(
                paint.scene,
                &output,
                paint.scale,
                paint.time,
                &self.theme,
                &mut self.fonts,
            );
        }
    }

    /// Steps the spring to the frame's time first, so that every frame
    /// shows where the card is when it is drawn. Once it has folded back,
    /// the settings are gone, and the engine destroys their surface.
    pub(super) fn draw_card(&mut self, paint: &mut Paint) {
        let Some(p) = &mut self.popup else {
            return;
        };
        let dt = p
            .drawn
            .map_or(1.0 / 60.0, |t| paint.time.duration_since(t).as_secs_f32());
        p.step(dt);
        let moving = p.moving();
        if p.drawn.is_some() && !moving {
            debug!(held = p.held(), out = p.out(), "panel at rest");
        }
        p.drawn = moving.then_some(paint.time);
        let (output, surface) = p.spec.parent;
        launcher::drawing_on(output);
        let pose = p.pose();
        let bar = p.bar();
        let now = Zoned::now();
        if let Some(m) = self.monitors.get(&output) {
            self.fonts.choose(&m.config.font);
        }
        let mut pen = Pen {
            fonts: &mut self.fonts,
            theme: &self.theme,
            scale: paint.scale,
            now: &now,
        };
        if let Some(m) = self.monitors.get(&output) {
            let look = liquid::Look::new(&m.config);
            liquid::draw(
                paint.scene,
                &p.edge,
                bar.as_ref(),
                &look,
                &pose,
                &self.theme,
            );
            // What the bar holds, on the bar drawn here, which goes as a card
            // covering the monitor grows over it: drawn after the card, it
            // would show through.
            let size = m.size();
            let shown = 1.0 - (2.0 * pose.covering).min(1.0);
            if let (Some(_), Some(panel), true) = (bar, m.panel(surface), shown > 0.0) {
                let faded = self.theme.faded(shown);
                let mut faint = Pen {
                    fonts: &mut *pen.fonts,
                    theme: &faded,
                    scale: paint.scale,
                    now: &now,
                };
                let (x, y) = panel.origin(size);
                panel.draw_contents(paint.scene, panel.size(size), Point::new(x, y), &mut faint);
            }
        }
        // What the panel holds, on the card as it is now.
        let (rect, mut fade) = (pose.rect(&p.edge), pose.opened() * p.resized());
        // The launcher's list grows and shrinks at every key, and shows
        // through it rather than fading out and in again.
        if self.content == Content::Widget(launcher::NAME) {
            fade = pose.opened();
        }
        let monitor = self.monitors.get(&output);
        match self.content {
            Content::Widget(name) => {
                if let Some(w) = monitor.and_then(|m| m.widget(surface, name)) {
                    let pointer = self.panel_pointer.map(|(x, y)| Point::new(x, y));
                    w.draw_panel(paint.scene, rect, fade, pointer, &mut pen);
                }
            }
            Content::Hover(name) => {
                let text = monitor
                    .and_then(|m| m.widget(surface, name))
                    .and_then(|w| w.hover(&now));
                if let (Some(text), Some(m)) = (text, monitor) {
                    let em = m.config.font.size;
                    let [p0, p1] = rect;
                    let middle = Point::new((p0.x + p1.x) / 2.0, (p0.y + p1.y) / 2.0);
                    let color = self.theme.on_surface.alpha(0.9 * fade);
                    pen.text(paint.scene, &text, middle, em, color);
                }
            }
            Content::Settings => {
                if let Some(m) = monitor {
                    self.settings.draw(
                        paint.scene,
                        rect,
                        fade,
                        &m.config,
                        m.size(),
                        &self.changes,
                        &mut pen,
                        paint.time,
                    );
                }
            }
        }
        if p.gone() {
            // The bar's own surface shows the bar again before the card's
            // goes, or there would be a frame without it.
            if self.carrying == Some((output, surface)) {
                self.carrying = None;
                self.handing_back = Some(Instant::now() + HANDING_BACK);
                self.redraw_also(On::Surface(output, surface));
            } else if self.handing_back.is_none() {
                self.popup = None;
            }
        }
    }
}
