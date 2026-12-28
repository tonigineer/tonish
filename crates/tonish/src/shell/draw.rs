use engine::{On, OutputId, Paint, SurfaceId};
use jiff::Zoned;
use renderer::{Point, Scene, Window};
use tracing::debug;

use super::{Content, Extra, Piece, Shell, light};
use crate::frame::{self, Tile};
use crate::hang::Place;
use crate::icons::symbols::Symbols;
use crate::landing;
use crate::liquid;
use crate::motion::smoothstep;
use crate::widgets::look::Own;
use crate::widgets::{Pen, hover, launcher, sheet};

/// A card going to another widget's place: what it held fades out as what
/// it holds now fades in, over this stretch of the way, as one crossfade,
/// so that the card is never empty half way, as it would be for two
/// frames if the one faded out before the other faded in.
const CROSSFADE: (f32, f32) = (0.25, 0.65);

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
        self.step_bar(out, surface, paint.time);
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
            let lit = self.pulse.lit(&monitor.config, paint.time);
            let frame = |scene: &mut Scene, tiles: &[Tile], origin: Point| {
                if let (Some(l), Some(f)) = (&layout, &screen.frame) {
                    frame::draw(scene, &l.rim, tiles, origin, &f.lit(lit), &self.theme);
                }
            };
            match piece {
                Piece::Tile(_) | Piece::Corner(..) if bare => {}
                Piece::Tile(tile) => {
                    let [origin, _] = tile.landed(monitor.config.scale);
                    frame(paint.scene, &[*tile], origin);
                    self.draw_light(monitor, On::Surface(out, surface), origin, paint);
                }
                Piece::Panel(_)
                    if self.carried(out, surface) || self.column_carries(out, surface) => {}
                Piece::Panel(p) => {
                    // On the frame's grid its surface starts on a whole
                    // physical pixel and its box a band inside that, which
                    // the engine rounds to one: up to half a physical pixel
                    // from where the panel has it, by which a line of the
                    // frame would step where it runs on from a tile.
                    let origin = if screen.frame.is_some_and(|f| f.gridded()) {
                        monitor.shows(p)[0]
                    } else {
                        let (x, y) = p.origin(size);
                        landing::point(Point::new(x, y), monitor.config.scale)
                    };
                    if let Some(l) = &layout {
                        frame(paint.scene, &l.bar, origin);
                    }
                    let now = Zoned::now();
                    let mut pen = Pen {
                        fonts: &mut self.fonts,
                        theme: &self.theme,
                        scale: paint.scale,
                        now: &now,
                        controls: monitor.config.controls,
                        icons: Symbols::from_config(&monitor.config),
                        shadow: monitor.config.shadow,
                        place: Some(Place {
                            origin,
                            screen: size,
                        }),
                        pulse: lit,
                    };
                    p.draw(paint.scene, paint.size, &mut pen);
                    self.draw_light(monitor, On::Surface(out, surface), origin, paint);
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
        let lit = self.pulse.lit(&m.config, paint.time);
        let mut look = liquid::Look::new(&m.config, &m.animation());
        look.edges = look.edges.lit(lit);
        let cards: Vec<_> = self.cards_on(output).collect();
        let (ids, moves) = (
            cards.iter().map(|p| p.id()).collect::<Vec<_>>(),
            cards.iter().any(|p| p.moving()),
        );
        // Each bar's body from one card of those hanging from it: one that
        // lets go of being the bar's island, whose concave corners the bar's
        // take on, or else one that hangs from the bar's own edge if any
        // does, which the bar stretches to where it is too short for it. An
        // island is the bar while it is one and draws none: given the body,
        // as the first of two when one opens while another folds, it left
        // the other without its bar.
        let body = |p: &liquid::Card| {
            let parent = p.spec.parent;
            let from = |q: &&liquid::Card| {
                q.spec.parent == parent && q.bar().is_some() && q.pose().island < 1.0
            };
            let island = |q: &&liquid::Card| q.pose().island > 0.0;
            let hangs = |q: &&liquid::Card| q.bar() == Some(q.edge);
            let first = (cards.iter().find(|q| from(q) && island(q)))
                .or_else(|| cards.iter().find(|q| from(q) && hangs(q)))
                .or_else(|| cards.iter().find(|q| from(q)));
            first.is_some_and(|q| std::ptr::eq(*q, p))
        };
        // The bar with its ends run on into the corners the cards are in,
        // which the card hanging from the bar's edge hangs from too.
        let reaching = |e: liquid::Edge| liquid::Edge {
            bar: (e.bar).map(|s| liquid::Bar {
                reach: self.bar_reach(output, &e, &look),
                ..s
            }),
            ..e
        };
        let mut layers = liquid::Layers::default();
        let mut bars = Vec::new();
        // Where the hovers the bars grow into show, for what they say.
        let mut islands = Vec::new();
        for &p in &cards {
            // A hover is no liquid, which would give it a bridge, a wobble
            // and a grip, and draw the bar's body on the popup: a plain
            // card, drawn below. One the bar grows into is the bar, which
            // only the liquid draws, and has none of those as its island.
            if p.is_passive() && !p.grows_bar() {
                continue;
            }
            let pose = p.pose();
            if p.grows_bar() {
                islands.push((p.id(), liquid::drawn_box(&p.edge, &look, &pose)));
            }
            let own = p.bar();
            let bar = own.filter(|_| body(p)).map(reaching);
            let edge = match bar {
                Some(b) if own == Some(p.edge) => b,
                _ => p.edge,
            };
            liquid::add(
                &mut layers,
                &edge,
                bar.as_ref(),
                &look,
                &pose,
                &self.theme,
                Some(Place::whole(m.size())),
            );
            if own.is_some() && !bars.contains(&p.spec.parent.1) {
                bars.push(p.spec.parent.1);
            }
        }
        let gone: Vec<f32> = (bars.iter())
            .map(|&s| {
                (cards.iter())
                    .filter(|q| q.spec.parent.1 == s)
                    .map(|q| q.hides_bar())
                    .fold(0.0, f32::max)
            })
            .collect();
        let now = Zoned::now();
        let mut pen = Pen {
            fonts: &mut self.fonts,
            theme: &self.theme,
            scale: paint.scale,
            now: &now,
            controls: m.config.controls,
            icons: Symbols::from_config(&m.config),
            shadow: m.config.shadow,
            place: Some(Place::whole(m.size())),
            pulse: self.pulse.lit(&m.config, paint.time),
        };
        // The hovers' badges before the liquid, so that the panel a click on
        // the widget opens grows out of the bar over its badge and the
        // badge's shadow, which fold back into the bar under it. What a hover
        // the bar grows into says comes after the liquid, on it.
        let look = m.config.hover;
        let mut on_islands = Vec::new();
        let em = m.config.font.size * look.size;
        let orientation = m.config.bar.orientation;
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
            let form = m.config.hover_form(name);
            let h = m.widget(p.spec.parent.1, name).and_then(|w| {
                if announced {
                    w.announcement(&now, form)
                } else {
                    w.hover(&now, form)
                }
            });
            if let Some(h) = h {
                if let Some(&(_, shows)) = islands.iter().find(|(id, _)| *id == p.id()) {
                    on_islands.push((p, name, h, shows));
                    continue;
                }
                let (rest, grow) = (p.rest_rect(), p.pose().grow);
                // Its line runs on from the bar's, in the bar's colours:
                // on its card, the widget's own colour takes the accent's
                // place, which a line in the accent would take on too.
                let bar = crate::panel::bar_edges(&m.config).resolved(pen.theme);
                let flush = super::place::hover_flush(p, hover::line(&look, bar));
                Own::of(name, &m.config).on_card(&mut pen, |pen| {
                    hover::draw_badge(
                        &h,
                        paint.scene,
                        pen,
                        &p.edge,
                        rest,
                        grow,
                        em,
                        &look,
                        bar,
                        orientation,
                        flush,
                    );
                });
            }
        }
        // Round the cards as this frame has them, before they are drawn, and
        // over their lines.
        let lights = (self.lights.get_mut(&output))
            .map(|l| l.round(m, layers.lines(), ids, moves, paint.time))
            .unwrap_or_default();
        layers.draw(paint.scene);
        let size = m.size();
        let (scene, scale) = (&mut *paint.scene, paint.scale);
        light::paint(
            scene,
            &lights,
            Point::default(),
            size,
            scale,
            &m.config,
            pen.theme,
        );
        // What the bars hold, on the bars drawn here.
        for (&s, gone) in bars.iter().zip(gone) {
            let Some(panel) = m.panel(s) else {
                continue;
            };
            // Where its own surface shows them, laid out at the size the
            // engine gives that surface, to the pixel, since they stand in
            // for those as they are, rather than fade from them.
            let [at, end] = m.shows(panel);
            let from = paint.scene.shapes.len();
            let shown = (end.x - at.x, end.y - at.y);
            panel.draw_contents(paint.scene, shown, at, &mut pen);
            paint.scene.fade(from, 1.0 - gone);
        }
        // Under the bar's widgets, laid out at the hover's own size, so that
        // the island no longer than the bar holds it in its middle, and faded
        // in as a drop's text is.
        for (p, name, h, shows) in on_islands {
            let own = Own::of(name, &m.config);
            let held = own.measure(pen.fonts, |fonts| hover::size(&h, fonts, em, orientation));
            let (length, depth) = liquid::along_across(p.edge.side, held);
            let [a, b] = p.rest_rect().map(|q| p.edge.local((q.x, q.y)));
            let (middle, far) = ((a.0 + b.0) / 2.0, a.1.max(b.1));
            let holds = (p.edge).rect(
                (middle - length / 2.0, far - depth),
                (middle + length / 2.0, far),
            );
            let fade = smoothstep(hover::DROP_TEXT.0, hover::DROP_TEXT.1, p.pose().grow);
            let before = paint.scene.set_window(Some(Window::new(shows)));
            own.on_card(&mut pen, |pen| {
                hover::draw(&h, paint.scene, pen, holds, em, fade, &look, orientation);
            });
            paint.scene.set_window(before);
        }
        let waiting = (self.others.iter()).map(|o| (&o.card, o.content, None));
        let pointer = self.panel_pointer.map(|(x, y)| Point::new(x, y));
        let leaving = self.leaving;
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
            let (rect, mut fade) = (pose.content(&p.edge), pose.opened() * p.resized());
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
            // Growing as the bar's island, what it holds shows before the
            // island has grown round it, laid out at its full size, and so
            // clipped to the island as it is drawn.
            let growing = pose.island > 0.0 && pose.grow < 1.0;
            let clip = match growing {
                true => {
                    let shapes = liquid::Look::new(&m.config, &m.animation());
                    let [d0, d1] = liquid::drawn_box(&p.edge, &shapes, &pose);
                    let [r0, r1] = rect;
                    Some([
                        Point::new(r0.x.max(d0.x), r0.y.max(d0.y)),
                        Point::new(r1.x.min(d1.x).max(r0.x), r1.y.min(d1.y).max(r0.y)),
                    ])
                }
                false => moving.then_some(rect),
            };
            let window = clip.map(|c| paint.scene.set_window(Some(Window::new(c))));
            match content {
                Content::Widget(name) => {
                    let left = leaving.filter(|&(_, id)| moving && id == p.id());
                    if let Some((Content::Widget(from), _)) = left
                        && let Some(w) = m.panel_widget(surface, from)
                    {
                        let out = fade * (1.0 - smoothstep(CROSSFADE.0, CROSSFADE.1, arrived));
                        if out > 0.0 {
                            Own::of(from, &m.config).on_card(&mut pen, |pen| {
                                w.draw_panel(paint.scene, rect, out, None, pen);
                            });
                        }
                    }
                    if let Some(w) = m.panel_widget(surface, name) {
                        let fade = if moving {
                            fade * smoothstep(CROSSFADE.0, CROSSFADE.1, arrived)
                        } else {
                            fade
                        };
                        Own::of(name, &m.config).on_card(&mut pen, |pen| {
                            w.draw_panel(paint.scene, rect, fade, pointer, pen);
                        });
                        if let Some(d) = w.next_change(&now) {
                            soonest = Some(soonest.map_or(d, |s| s.min(d)));
                        }
                    }
                }
                // Drawn before the liquid, above.
                Content::Hover(_) => {}
            }
            if let Some(before) = window {
                paint.scene.set_window(before);
            }
            if !p.is_passive() && !p.is_bare() {
                let [p0, p1] = rect;
                let button = p.button();
                let at = Point::new(p1.x - button.0, p0.y + button.1);
                let lit = p.button_lit();
                sheet::button(paint.scene, &mut pen, at, button.0, pose.pin, lit, fade);
            }
        }
        let corners = m.config.corners;
        self.draw_indicator_beside(output, paint);
        if corners.radius > 0.0 && !self.bare(output) {
            let color = self.theme.or_surface(corners.color);
            frame::corners_over(
                paint.scene,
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
            && !(self.popup.as_ref()).is_some_and(|p| p.id() == id && p.arrived() < CROSSFADE.1)
        {
            self.drop_leaving();
        }
        self.draw_fullscreen(output, paint);
        self.reap();
    }

    /// The panel filling monitor `output`, over everything else on its
    /// popup, the whole popup its box. The cards under it are drawn all
    /// the same, so that they are where they were as it goes back.
    fn draw_fullscreen(&mut self, output: OutputId, paint: &mut Paint) {
        if !self.filled(output) {
            return;
        }
        let (Some(p), Content::Widget(name)) = (&self.popup, self.content) else {
            return;
        };
        let Some(m) = self.monitors.get(&output) else {
            return;
        };
        let Some(w) = m.panel_widget(p.spec.parent.1, name) else {
            return;
        };
        let (width, height) = m.size();
        let rect = [Point::new(0.0, 0.0), Point::new(width, height)];
        let pointer = self.panel_pointer.map(|(x, y)| Point::new(x, y));
        let now = Zoned::now();
        let mut pen = Pen {
            fonts: &mut self.fonts,
            theme: &self.theme,
            scale: paint.scale,
            now: &now,
            controls: m.config.controls,
            icons: Symbols::from_config(&m.config),
            shadow: m.config.shadow,
            place: Some(Place::whole(m.size())),
            pulse: self.pulse.lit(&m.config, paint.time),
        };
        Own::of(name, &m.config).on_card(&mut pen, |pen| {
            w.draw_fullscreen(paint.scene, rect, pointer, pen);
        });
    }
}
