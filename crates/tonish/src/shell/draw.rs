use engine::{On, OutputId, Paint, SurfaceId};
use jiff::Zoned;
use renderer::{Point, RoundedRect, Scene, Window};
use tracing::debug;

use super::{Content, Extra, Piece, Shell};
use crate::config::Config;
use crate::frame::{self, Tile};
use crate::icons::symbols::Symbols;
use crate::liquid;
use crate::motion::smoothstep;
use crate::theme::Theme;
use crate::widgets::{Pen, hover, launcher, sheet};

/// The settings' sheet grows from this share of its size to all of it, as
/// it opens, about its middle; what it holds shows over the rest of the
/// way from `HOLDS_FROM` of it, laid out at its full size, so that its
/// columns and its measured text never reflow as it grows.
const ZOOM_FROM: f32 = 0.96;
const HOLDS_FROM: f32 = 0.4;

/// A card going to another widget's place: what it held fades out over the
/// first of these shares of the way, and what it holds now fades in from
/// the second, so that the two never show over each other. They are the
/// timings of the animated sketch the user chose the move from.
const FADED_OUT: f32 = 0.35;
const FADES_IN: f32 = 0.55;

impl Shell {
    /// Whether monitor `output` leaves out its frame and its corners, for a
    /// window in fullscreen on it. They draw nothing then, rather than go:
    /// without them, every surface after them in the list would be made
    /// anew, and Hyprland shows a top-layer surface made while a window is
    /// fullscreen over that window, the bar too, as its
    /// `layers:allow_new_top_layers_over_existing_fullscreen` does by
    /// default.
    pub(super) fn bare(&self, output: OutputId) -> bool {
        let over = (self.monitors.get(&output)).is_some_and(|m| m.config.corners.over_fullscreen);
        !over && self.fullscreen.contains(&output)
    }

    /// Its frame's tiles and its corners, which a reshape that keeps their
    /// surfaces doesn't draw again.
    pub(super) fn redraw_frame(&mut self, output: OutputId) {
        let Some(monitor) = self.monitors.get(&output) else {
            return;
        };
        let size = monitor.size();
        let frame: Vec<SurfaceId> = (monitor.screen.pieces(size).iter())
            .enumerate()
            .filter(|(_, p)| matches!(p, Piece::Tile(_) | Piece::Corner(..)))
            .map(|(i, _)| SurfaceId(i))
            .collect();
        for surface in frame {
            self.redraw_also(On::Surface(output, surface));
        }
    }

    pub(super) fn draw_surface(&mut self, out: OutputId, surface: SurfaceId, paint: &mut Paint) {
        let Some(monitor) = self.monitors.get(&out) else {
            return;
        };
        launcher::on_monitor(out);
        self.fonts.choose(&monitor.config.font);
        let screen = &monitor.screen;
        let size = monitor.size();
        if let Some(piece) = screen.pieces(size).get(surface.0) {
            let bare = self.bare(out);
            let layout = screen.layout(size);
            let frame = |scene: &mut Scene, tiles: &[Tile], origin: Point| {
                if let (Some(l), Some(f)) = (&layout, &screen.frame) {
                    frame::draw(scene, &l.rim, tiles, origin, f, &self.theme);
                }
            };
            match piece {
                Piece::Tile(_) | Piece::Corner(..) if bare => {}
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
                        icons: Symbols::from_config(&monitor.config),
                    };
                    p.draw(paint.scene, paint.size, &mut pen);
                }
                Piece::Room(..) => {}
                Piece::Corner(toward, c) => {
                    let color = self.theme.or_surface(c.color);
                    frame::corner(paint.scene, *toward, paint.size.0, color);
                }
            }
        } else {
            match self.extra(On::Surface(out, surface)) {
                Some(Extra::Hud) => {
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
                Some(Extra::Tab) => self.draw_tab(out, paint),
                Some(Extra::Indicator) => self.draw_indicator(out, paint),
                Some(Extra::Notifications) => self.draw_column(out, paint),
                Some(Extra::Edge) | None => {}
            }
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
        launcher::on_monitor(output);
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
        for &p in &cards {
            // A hover and the settings are no liquid, which would give a
            // hover a neck, a wobble and a grip, and draw the bar's body on
            // the popup: plain cards, the hovers drawn below and the
            // settings in their content's turn.
            if p.is_passive() || p.is_modal() {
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
        }
        let now = Zoned::now();
        let mut pen = Pen {
            fonts: &mut self.fonts,
            theme: &self.theme,
            scale: paint.scale,
            now: &now,
            controls: m.config.controls,
            icons: Symbols::from_config(&m.config),
        };
        // The hovers' badges before the liquid, so that the panel a click on
        // the widget opens grows out of the bar over its badge, which folds
        // back into the bar under it.
        let look = m.config.hover;
        let em = m.config.font.size * look.size;
        let open = (self.others.iter().map(|o| (&o.card, o.content)))
            .chain((self.popup.iter()).map(|p| (p, self.content)));
        for (p, content) in open {
            let Content::Hover(name) = content else {
                continue;
            };
            if p.spec.parent.0 != output {
                continue;
            }
            let announced = self.announced.is_some_and(|a| a.card == p.id());
            let h = m.widget(p.spec.parent.1, name).and_then(|w| {
                if announced {
                    w.announcement(&now)
                } else {
                    w.hover(&now)
                }
            });
            if let Some(h) = h {
                let (rest, grow) = (p.rest_rect(), p.pose().grow);
                let border = m.config.border;
                hover::draw_badge(
                    &h,
                    paint.scene,
                    &mut pen,
                    &p.edge,
                    rest,
                    grow,
                    em,
                    &look,
                    border,
                );
            }
        }
        layers.draw(paint.scene);
        // What the bars hold, on the bars drawn here.
        let size = m.size();
        for panel in bars.iter().filter_map(|&s| m.panel(s)) {
            let (x, y) = panel.origin(size);
            panel.draw_contents(paint.scene, panel.size(size), Point::new(x, y), &mut pen);
        }
        let waiting = (self.others.iter()).map(|o| (&o.card, o.content, None));
        let pointer = self.panel_pointer.map(|(x, y)| Point::new(x, y));
        let leaving = self.leaving;
        let mut settings_sheet = 0..0;
        // The soonest a panel drawn here changes by itself, which may be
        // sooner than the tick worked out before it showed: the system's
        // graph slides only while its panel shows.
        let mut soonest: Option<std::time::Duration> = None;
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
                Content::Widget(name) => {
                    (m.panel_widget(surface, name)).is_some_and(|w| w.draws_resize())
                }
                _ => false,
            };
            if content == Content::Widget(launcher::NAME) || own {
                fade = pose.opened();
            }
            // Going to another widget's place, what it holds fades in by how
            // far it has gone rather than by its size, and what it held
            // fades out, both clipped to it, as one or the other is larger
            // than it for part of the way.
            let arrived = p.arrived();
            let moving = arrived < 1.0;
            if moving {
                fade = pose.opened();
            }
            let window = moving.then(|| paint.scene.set_window(Some(Window::new(rect))));
            match content {
                Content::Widget(name) => {
                    let left = leaving.filter(|&(_, id)| moving && id == p.id());
                    if let Some((Content::Widget(from), _)) = left
                        && let Some(w) = m.panel_widget(surface, from)
                    {
                        let out = fade * (1.0 - smoothstep(0.0, FADED_OUT, arrived));
                        if out > 0.0 {
                            w.draw_panel(paint.scene, rect, out, None, &mut pen);
                        }
                    }
                    if let Some(w) = m.panel_widget(surface, name) {
                        let fade = if moving {
                            fade * smoothstep(FADES_IN, 1.0, arrived)
                        } else {
                            fade
                        };
                        w.draw_panel(paint.scene, rect, fade, pointer, &mut pen);
                        if let Some(d) = w.next_change(&now) {
                            soonest = Some(soonest.map_or(d, |s| s.min(d)));
                        }
                    }
                }
                // Drawn before the liquid, above.
                Content::Hover(_) => {}
                Content::Settings => {
                    if p.is_modal() {
                        let from = paint.scene.shapes.len();
                        fade = modal(paint.scene, p, &self.theme, &m.config);
                        settings_sheet = from..paint.scene.shapes.len();
                    }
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
            if let Some(before) = window {
                paint.scene.set_window(before);
            }
            if !p.is_passive() && !p.is_bare() {
                let [p0, p1] = rect;
                let at = Point::new(p1.x - p.button.0, p0.y + p.button.1);
                let lit = p.button_lit();
                sheet::button(paint.scene, &mut pen, at, p.button.0, pose.pin, lit, fade);
            }
        }
        // The settings' sheet rounds itself as the monitor's corners are, and
        // a corner laid over what it rounds off would lay a translucent
        // colour twice.
        let corners = m.config.corners;
        self.draw_indicator_beside(output, paint);
        if corners.radius > 0.0 && !self.bare(output) {
            let color = self.theme.or_surface(corners.color);
            frame::corners_over(
                paint.scene,
                settings_sheet,
                size,
                (0.0, 0.0),
                corners.radius,
                paint.scale,
                color,
            );
        }
        if let Some(d) = soonest {
            let due = std::time::Instant::now() + d;
            if self.tick.is_none_or(|t| due < t) {
                self.tick = Some(due);
            }
        }
        if let Some((_, id)) = self.leaving
            && !(self.popup.as_ref()).is_some_and(|p| p.id() == id && p.arrived() < FADED_OUT)
        {
            self.drop_leaving();
        }
        self.reap();
    }
}

/// The turn of modal card `p`, before what it holds: its sheet, zoomed about
/// its middle as far as it has grown. Returns how far what it holds shows.
fn modal(scene: &mut Scene, p: &liquid::Card, theme: &Theme, config: &Config) -> f32 {
    let shown = p.pose().grow.clamp(0.0, 1.0);
    let [a, b] = p.rect();
    let k = ZOOM_FROM + (1.0 - ZOOM_FROM) * shown;
    let middle = Point::new((a.x + b.x) / 2.0, (a.y + b.y) / 2.0);
    let half = ((b.x - a.x) / 2.0 * k, (b.y - a.y) / 2.0 * k);
    // Covering the monitor, it stands in for the monitor's own surface, and
    // rounds its corners as the monitor's are. It has no dim, shadow or line
    // round it, since once it has opened nothing shows there, and on the CPU
    // each would cost a layer the monitor's size at every frame of its zoom.
    let r = config.corners.radius.min(half.0.min(half.1));
    scene.push(RoundedRect {
        p0: Point::new(middle.x - half.0, middle.y - half.1),
        p1: Point::new(middle.x + half.0, middle.y + half.1),
        radii: [r; 4],
        color: theme.surface.alpha(shown),
    });
    ((shown - HOLDS_FROM) / (1.0 - HOLDS_FROM)).clamp(0.0, 1.0)
}
