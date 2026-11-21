use engine::{On, OutputId, Paint, SurfaceId};
use jiff::Zoned;
use renderer::{Point, Scene};
use tracing::debug;

use super::{Content, Piece, Shell};
use crate::frame::{self, Tile};
use crate::liquid;
use crate::widgets::{Pen, launcher, sheet};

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
                        controls: monitor.config.controls,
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

    /// Every card on the popup of monitor `output`, each stepped to the
    /// frame's time first, so that every frame shows where the cards are
    /// when it is drawn: their liquid, the waiting ones first, then what
    /// the bars they hang from hold, once, and then what each holds.
    pub(super) fn draw_cards(&mut self, output: OutputId, paint: &mut Paint) {
        let step = |p: &mut liquid::Card| {
            let dt = (p.drawn).map_or(1.0 / 60.0, |t| paint.time.duration_since(t).as_secs_f32());
            p.step(dt);
            let moving = p.moving();
            if p.drawn.is_some() && !moving {
                debug!(held = p.held(), out = p.out(), "panel at rest");
            }
            p.drawn = moving.then_some(paint.time);
        };
        self.place_buttons(output);
        let sides = self.offer_sides(output);
        (self.others.iter_mut().map(|o| &mut o.card))
            .chain(&mut self.popup)
            .filter(|p| p.spec.parent.0 == output)
            .for_each(step);
        self.carry_docked(output, &sides);
        launcher::drawing_on(output);
        let Some(m) = self.monitors.get(&output) else {
            self.reap();
            return;
        };
        self.fonts.choose(&m.config.font);
        let look = liquid::Look::new(&m.config);
        let cards: Vec<_> = self.cards_on(output).collect();
        // Each bar's body from one card of those hanging from it, one that
        // hangs from the bar's own edge if any does, which the bar stretches
        // to where it is too short for it.
        let body = |p: &liquid::Card| {
            let parent = p.spec.parent;
            let from = |q: &&liquid::Card| q.spec.parent == parent && q.bar().is_some();
            let hangs = |q: &&liquid::Card| q.bar() == Some(q.edge);
            let first = (cards.iter().find(|q| from(q) && hangs(q)))
                .or_else(|| cards.iter().find(|q| from(q)));
            first.is_some_and(|q| std::ptr::eq(*q, p))
        };
        let mut layers = liquid::Layers::default();
        let mut bars = Vec::new();
        let mut covering = 0.0f32;
        for &p in &cards {
            // A hover is no liquid: a plain card, which its content's turn
            // draws, so that it never comes out of the bar as a panel does.
            if p.is_passive() {
                continue;
            }
            let pose = p.pose();
            let bar = p.bar().filter(|_| body(p));
            liquid::add(
                &mut layers,
                &p.edge,
                bar.as_ref(),
                &look,
                &pose,
                &self.theme,
            );
            if bar.is_some() {
                bars.push(p.spec.parent.1);
            }
            covering = covering.max(pose.covering);
        }
        layers.draw(paint.scene);
        let now = Zoned::now();
        let mut pen = Pen {
            fonts: &mut self.fonts,
            theme: &self.theme,
            scale: paint.scale,
            now: &now,
            controls: m.config.controls,
        };
        // What the bars hold, on the bars drawn here, which goes as a card
        // covering the monitor grows over it: drawn after the card, it
        // would show through.
        let size = m.size();
        let shown = 1.0 - (2.0 * covering).min(1.0);
        if shown > 0.0 {
            let faded = self.theme.faded(shown);
            let mut faint = Pen {
                fonts: &mut *pen.fonts,
                theme: &faded,
                scale: paint.scale,
                now: &now,
                controls: pen.controls,
            };
            for panel in bars.iter().filter_map(|&s| m.panel(s)) {
                let (x, y) = panel.origin(size);
                panel.draw_contents(paint.scene, panel.size(size), Point::new(x, y), &mut faint);
            }
        }
        let waiting = (self.others.iter()).map(|o| (&o.card, o.content, None));
        let pointer = self.panel_pointer.map(|(x, y)| Point::new(x, y));
        let active = (self.popup.iter()).map(|p| (p, self.content, pointer));
        for (p, content, pointer) in waiting.chain(active) {
            if p.spec.parent.0 != output {
                continue;
            }
            let pose = p.pose();
            // What the card holds, on the card as it is now.
            let (rect, mut fade) = (pose.rect(&p.edge), pose.opened() * p.resized());
            let surface = p.spec.parent.1;
            // The launcher's list grows and shrinks at every key, and shows
            // through it rather than fading out and in again; a widget that
            // moves its own panel to its new size does as well.
            let own = match content {
                Content::Widget(name) => m.widget(surface, name).is_some_and(|w| w.draws_resize()),
                _ => false,
            };
            if content == Content::Widget(launcher::NAME) || own {
                fade = pose.opened();
            }
            match content {
                Content::Widget(name) => {
                    if let Some(w) = m.widget(surface, name) {
                        w.draw_panel(paint.scene, rect, fade, pointer, &mut pen);
                    }
                }
                Content::Hover(name) => {
                    // At its own size and place from the first frame, fading
                    // in as it opens and out as it folds, a few pixels
                    // sliding toward its place, as a tooltip shows.
                    let look = m.config.hover;
                    let shown = pose.opened().clamp(0.0, 1.0);
                    let [a, b] = p.rest_rect();
                    let slide = (1.0 - shown) * 4.0;
                    let (dx, dy) = p.edge.vector((0.0, -slide));
                    let rect = [
                        Point::new(a.x + dx, a.y + dy),
                        Point::new(b.x + dx, b.y + dy),
                    ];
                    let [p0, p1] = rect;
                    let r = look.radius.min((p1.x - p0.x).min(p1.y - p0.y) / 2.0);
                    crate::widgets::hover::shadow(paint.scene, rect, r, look.shadow * shown);
                    paint.scene.push(renderer::RoundedRect {
                        p0,
                        p1,
                        radii: [r; 4],
                        color: self.theme.surface.alpha(shown),
                    });
                    let edge = self.theme.on_surface.alpha(0.18 * shown);
                    crate::widgets::hover::border(paint.scene, rect, r, look.border, edge);
                    let fade = shown;
                    if let Some(h) = m.widget(surface, name).and_then(|w| w.hover(&now)) {
                        let em = m.config.font.size * look.size;
                        crate::widgets::hover::draw(
                            &h,
                            paint.scene,
                            &mut pen,
                            rect,
                            em,
                            fade,
                            &look,
                        );
                    }
                }
                Content::Settings => {
                    self.settings.draw(
                        paint.scene,
                        rect,
                        fade,
                        &m.config,
                        size,
                        &self.changes,
                        &mut pen,
                        paint.time,
                    );
                }
            }
            if !p.is_passive() && !p.is_bare() {
                let [p0, p1] = rect;
                let at = Point::new(p1.x - p.button.0, p0.y + p.button.1);
                let lit = p.button_lit();
                sheet::button(paint.scene, &mut pen, at, p.button.1, pose.pin, lit, fade);
            }
        }
        self.reap();
    }
}
