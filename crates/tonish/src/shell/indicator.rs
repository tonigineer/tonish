use std::time::Instant;

use engine::{Button, On, OutputId, Paint, Scroll, Side, SurfaceId, SurfaceSpec};
use jiff::Zoned;
use tracing::debug;

use super::{Extra, Monitor, Shell};
use crate::frame;
use crate::hud;
use crate::icons::symbols::Symbols;
use crate::liquid::Edge;
use crate::widgets::Pen;
use crate::widgets::sound::Target;
use crate::widgets::sound::indicator::{self, EDGE_REST, Form, LINGER, Levels, Look, Showing};

/// The monitor whose right edge the pointer is on, since when, and
/// whether it has brought the indicator out there, which it does once
/// it has rested there for [`EDGE_REST`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct EdgeRest {
    pub(super) output: OutputId,
    pub(super) since: Instant,
    pub(super) brought: bool,
}

/// The monitor's right edge, which the sound's indicator comes out of: the
/// frame's inside one where a frame runs along it, else the monitor's own,
/// between its corners, in tonish's pixels.
pub(super) fn right_edge(monitor: &Monitor) -> Edge {
    let size = monitor.size();
    let screen = &monitor.screen;
    let corners = screen.corners.radius;
    let edges = frame::edges(size, screen.frame.as_ref(), corners, &screen.panels);
    (edges.into_iter())
        .filter(|e| e.side == Side::Left)
        .max_by(|a, b| a.edge.total_cmp(&b.edge))
        .unwrap_or(Edge {
            side: Side::Left,
            edge: size.0,
            overlap: 0.0,
            screen: size,
            straight: (corners, size.1 - corners),
            bar: None,
        })
}

impl Shell {
    /// The surface of extra `e` on `monitor`.
    pub(super) fn extra_spec(&self, monitor: &Monitor, e: Extra) -> SurfaceSpec {
        match e {
            Extra::Hud => hud::Hud::surface(),
            Extra::Edge => indicator::edge_surface(&right_edge(monitor)),
            Extra::Tab => self.tab_spec(monitor.output.id),
            Extra::Indicator => {
                let showing =
                    (self.indicator.as_ref()).expect("the indicator is listed only while it shows");
                let look = Look::new(&monitor.config);
                indicator::surface(showing, &look, &right_edge(monitor))
            }
            Extra::Notifications => self.column_spec(monitor.output.id),
        }
    }

    /// Whether `monitor` lists the strip along its right edge: while the
    /// settings have the edge bring the indicator out, and no fullscreen
    /// window covers the monitor, which a game's pointer should never
    /// catch on.
    pub(super) fn edge_listed(&self, monitor: &Monitor) -> bool {
        let sound = &monitor.config.sound;
        sound.indicator && sound.edge && !self.fullscreen.contains(&monitor.output.id)
    }

    /// The surface extra `e` is on monitor `output`, while it is listed.
    pub(super) fn extra_surface(&self, output: OutputId, e: Extra) -> Option<SurfaceId> {
        let m = self.monitors.get(&output)?;
        let i = self.extras(m).iter().position(|&x| x == e)?;
        Some(SurfaceId(m.screen.pieces(m.size()).len() + i))
    }

    fn redraw_indicator(&mut self, output: OutputId) {
        if let Some(si) = self.extra_surface(output, Extra::Indicator) {
            self.redraw_also(On::Surface(output, si));
        }
    }

    /// The monitors that show a fullscreen window, which only Hyprland
    /// tells.
    fn fullscreen_monitors(&self) -> Vec<OutputId> {
        let mut ids: Vec<_> = (self.monitors.iter())
            .filter(|(_, m)| (m.output.name.as_deref()).is_some_and(crate::hyprland::fullscreen))
            .map(|(id, _)| *id)
            .collect();
        ids.sort_by_key(|id| id.0);
        ids
    }

    /// After Hyprland's desktop changed: a monitor whose fullscreen window
    /// came or went gains or loses its edge.
    pub(super) fn fullscreen_changed(&mut self) {
        let fullscreen = self.fullscreen_monitors();
        if fullscreen != self.fullscreen {
            self.fullscreen = fullscreen;
            self.reshape = true;
        }
    }

    /// Where a change shows, of the sound or a notification: on
    /// Hyprland's focused monitor, else on the monitor the pointer was last
    /// on, else on the first.
    pub(super) fn focused_monitor(&self) -> Option<OutputId> {
        let focused = crate::hyprland::focused_monitor().and_then(|name| self.named(&name));
        focused
            .or(self.pointer_on.filter(|id| self.monitors.contains_key(id)))
            .or_else(|| self.monitors.keys().min_by_key(|id| id.0).copied())
    }

    /// After the sound's reader read it again: a change of the output's or
    /// the input's level brings the indicator out, and its meters move to
    /// what they show, a device switched in included.
    pub(super) fn sound_changed(&mut self) {
        let before = std::mem::replace(&mut self.levels, Levels::read());
        if let Some(t) = indicator::changed(&before, &self.levels) {
            self.show_indicator(Some((t, &before)), None);
        }
        if let Some(s) = self.indicator.as_mut().filter(|s| !s.gone())
            && s.follow(&self.levels)
        {
            let output = s.output;
            self.redraw_indicator(output);
        }
    }

    /// After the settings changed: the indicator that is out takes those of
    /// its monitor. It asks for no frame of its own, since a change of the
    /// settings draws every surface again, which starts its meters moving.
    pub(super) fn retune_indicator(&mut self) {
        if let Some(s) = &mut self.indicator
            && let Some(m) = self.monitors.get(&s.output)
        {
            s.retune(&self.levels, &m.config);
        }
    }

    /// The indicator out, after a change of a level from the levels before
    /// it, or with none, from the right edge of monitor `on`: where it
    /// shows, still or again, it stays on its monitor, but for the edge of
    /// another.
    fn show_indicator(&mut self, change: Option<(Target, &Levels)>, on: Option<OutputId>) {
        let changed = change.map(|(t, _)| t);
        let now = Instant::now();
        if let Some(s) = self.indicator.as_mut()
            && !s.gone()
            && on.is_none_or(|o| o == s.output)
        {
            s.again(changed, now);
            let output = s.output;
            self.redraw_indicator(output);
            return;
        }
        let Some(output) = on.or_else(|| self.focused_monitor()) else {
            return;
        };
        let Some(m) = self.monitors.get(&output) else {
            return;
        };
        if !m.config.sound.indicator {
            return;
        }
        // The edge is never listed over a fullscreen window, so only a
        // change comes here then.
        let form = match changed {
            Some(_) if self.fullscreen.contains(&output) => Form::Line,
            _ => Form::Columns,
        };
        match changed {
            Some(t) => {
                debug!(monitor = %hud::name(&m.output), target = ?t, "sound indicator shown")
            }
            None => debug!(monitor = %hud::name(&m.output), "sound indicator from the edge"),
        }
        self.fonts.choose(&m.config.font);
        let columns = Look::new(&m.config).measure(&mut self.fonts);
        // The edge brings the levels out still, as they are.
        let before = change.map_or(&self.levels, |(_, before)| before);
        let levels = [before, &self.levels];
        let width = m.size().0;
        self.indicator = Some(Showing::new(
            output, form, changed, columns, width, levels, now, &m.config,
        ));
        self.reshape = true;
    }

    /// Whether the pointer keeps the indicator out: on it, or on the edge
    /// that brought it out.
    fn indicator_held(&self) -> bool {
        let Some(s) = &self.indicator else {
            return false;
        };
        s.pointer.is_some() || self.edge.is_some_and(|e| e.output == s.output && e.brought)
    }

    /// Asked with every [`App::to_redraw`](engine::App::to_redraw): the
    /// edge brings the indicator out once the pointer has rested on it,
    /// and the indicator goes back in once its time is up, unless the
    /// pointer holds it.
    pub(super) fn step_indicator(&mut self) {
        let now = Instant::now();
        if let Some(rest) = self.edge
            && !rest.brought
            && rest.since + EDGE_REST <= now
        {
            self.edge = Some(EdgeRest {
                brought: true,
                ..rest
            });
            // Without the sound to be read, there is nothing to bring out.
            if self.levels.any() {
                self.show_indicator(None, Some(rest.output));
            }
        }
        let held = self.indicator_held();
        let Some(s) = &mut self.indicator else {
            return;
        };
        let output = s.output;
        if s.gone() {
            self.indicator = None;
            self.reshape = true;
        } else if held && s.going_back() {
            s.out();
            self.redraw_indicator(output);
        } else if !held && !s.going_back() && s.until <= now {
            s.back();
            self.redraw_indicator(output);
        }
    }

    /// When the edge or the indicator next changes by itself.
    pub(super) fn indicator_due(&self) -> Option<Instant> {
        let rest = (self.edge)
            .filter(|e| !e.brought)
            .map(|e| e.since + EDGE_REST);
        let back = (self.indicator.as_ref())
            .filter(|s| !s.going_back() && !self.indicator_held())
            .map(|s| s.until);
        rest.into_iter().chain(back).min()
    }

    /// The indicator, its look, its surface's size, and the right edge it
    /// comes out of, on monitor `output`, where it shows.
    pub(super) fn indicator_place(
        &self,
        output: OutputId,
    ) -> Option<(&Showing, Look, (f32, f32), Edge)> {
        let m = self.monitors.get(&output)?;
        let s = self.indicator.as_ref().filter(|s| s.output == output)?;
        let (look, right) = (Look::new(&m.config), right_edge(m));
        let spec = indicator::surface(s, &look, &right);
        Some((s, look, (spec.size.0 as f32, spec.size.1 as f32), right))
    }

    /// Its frame, stepped to the frame's time first. Once it has gone back
    /// in, its surface goes.
    pub(super) fn draw_indicator(&mut self, out: OutputId, paint: &mut Paint) {
        let Some(m) = self.monitors.get(&out) else {
            return;
        };
        let Some(s) = self.indicator.as_mut().filter(|s| s.output == out) else {
            return;
        };
        s.step(paint.time);
        if s.gone() {
            self.indicator = None;
            self.reshape = true;
            return;
        }
        let form = s.form;
        self.fonts.choose(&m.config.font);
        let (look, right) = (Look::new(&m.config), right_edge(m));
        let now = Zoned::now();
        let mut pen = Pen {
            fonts: &mut self.fonts,
            theme: &self.theme,
            scale: paint.scale,
            now: &now,
            controls: m.config.controls,
            icons: Symbols::from_config(&m.config),
        };
        indicator::draw(paint.scene, &mut pen, s, &look, paint.size, &right);
        // The line is on the overlay layer, the one layer over a fullscreen
        // window, as the corners' surfaces are, and made after them, so it
        // lies over them: it lays the corners over its own ends.
        let corners = m.config.corners;
        if form == Form::Line && corners.radius > 0.0 {
            let screen = m.size();
            frame::corners_over(
                paint.scene,
                0..0,
                screen,
                (0.0, screen.1 - paint.size.1),
                corners.radius,
                paint.scale,
                self.theme.or_surface(corners.color),
            );
        }
    }

    /// Whether the indicator moves, for its frames.
    pub(super) fn indicator_moving(&self) -> bool {
        self.indicator.as_ref().is_some_and(Showing::moving)
    }

    // ── Pointer ─────────────────────────────────────────────────────────────

    /// The pointer moved to `at` on `on`. Returns whether `on` is the edge
    /// or the indicator, which nothing else hears of.
    pub(super) fn indicator_moved(&mut self, on: On, at: (f32, f32)) -> bool {
        let On::Surface(output, _) = on else {
            return false;
        };
        match self.extra(on) {
            Some(Extra::Edge) => {
                if self.edge.is_none_or(|e| e.output != output) {
                    self.edge = Some(EdgeRest {
                        output,
                        since: Instant::now(),
                        brought: false,
                    });
                }
                true
            }
            Some(Extra::Indicator) => {
                if let Some(s) = &mut self.indicator {
                    let came = s.pointer.is_none();
                    s.pointer = Some(at);
                    // Both levels at full strength, now that the pointer
                    // has come for them.
                    if came {
                        s.changed = None;
                        s.out();
                        self.redraw_indicator(output);
                    }
                }
                true
            }
            _ => false,
        }
    }

    /// The pointer left `on`: off the edge and the indicator both, the
    /// indicator stays [`LINGER`] longer at least.
    pub(super) fn indicator_left(&mut self, on: On) -> bool {
        match self.extra(on) {
            Some(Extra::Edge) => self.edge = None,
            Some(Extra::Indicator) => {
                if let Some(s) = &mut self.indicator {
                    s.pointer = None;
                }
            }
            _ => return false,
        }
        if !self.indicator_held()
            && let Some(s) = &mut self.indicator
        {
            s.until = s.until.max(Instant::now() + LINGER);
        }
        true
    }

    /// The wheel over `on`: over a level on the indicator, it turns it.
    pub(super) fn indicator_scrolled(&mut self, on: On, at: (f32, f32), scroll: Scroll) -> bool {
        let On::Surface(output, _) = on else {
            return false;
        };
        match self.extra(on) {
            Some(Extra::Indicator) => {
                if let Scroll::Steps(steps) = scroll
                    && steps != 0.0
                    && let Some((s, look, size, right)) = self.indicator_place(output)
                {
                    indicator::scroll(s, &look, size, &right, at, steps);
                }
                true
            }
            Some(Extra::Edge) => true,
            _ => false,
        }
    }

    /// A press on `on`: on a level's icon on the indicator, it mutes it. As
    /// any other press on tonish's surfaces, it folds the loose card.
    pub(super) fn indicator_pressed(&mut self, on: On, at: (f32, f32), button: Button) -> bool {
        let On::Surface(output, _) = on else {
            return false;
        };
        match self.extra(on) {
            Some(Extra::Indicator | Extra::Edge) => {}
            _ => return false,
        }
        if self.extra(on) == Some(Extra::Indicator)
            && button == Button::Left
            && let Some((s, look, size, right)) = self.indicator_place(output)
        {
            indicator::press(s, &look, size, &right, at);
        }
        if self.loose() {
            self.close();
        }
        true
    }

    /// Whether a click at `at` on `on`, where it is the indicator, does
    /// something.
    pub(super) fn indicator_pressable(&self, on: On, at: (f32, f32)) -> bool {
        let On::Surface(output, _) = on else {
            return false;
        };
        self.extra(on) == Some(Extra::Indicator)
            && (self.indicator_place(output)).is_some_and(|(s, look, size, right)| {
                indicator::pressable(s, &look, size, &right, at)
            })
    }
}
