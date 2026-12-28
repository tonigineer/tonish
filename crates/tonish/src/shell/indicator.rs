use std::collections::HashMap;
use std::time::{Duration, Instant};

use engine::{Button, On, OutputId, Paint, Scroll, Side, SurfaceId, SurfaceSpec};
use jiff::Zoned;
use tracing::debug;

use super::{Content, Extra, Monitor, Shell};
use crate::config::{LineEdge, SoundFullscreen};
use crate::frame;
use crate::hud;
use crate::icons::symbols::Symbols;
use crate::liquid::{self, Edge};
use crate::widgets::sound::indicator::{self, Form, Kind, LINGER, Levels, Look, Showing};
use crate::widgets::{Pen, brightness, power};

/// The monitor whose right edge the pointer is on, since when, and
/// whether it has brought the indicator out there, which it does once
/// it has rested there for that monitor's `sound.edge_delay`.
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
    /// settings have the edge bring the indicator out, holding a level, and
    /// no fullscreen window covers the monitor, which a game's pointer
    /// should never catch on.
    pub(super) fn edge_listed(&self, monitor: &Monitor) -> bool {
        let sound = &monitor.config.sound;
        let holds = sound.indicator_output || sound.indicator_input || sound.indicator_brightness;
        sound.indicator && sound.edge && holds && !self.fullscreen.contains(&monitor.output.id)
    }

    /// The surface extra `e` is on monitor `output`, while it is listed.
    pub(super) fn extra_surface(&self, output: OutputId, e: Extra) -> Option<SurfaceId> {
        let m = self.monitors.get(&output)?;
        let i = self.extras(m).iter().position(|&x| x == e)?;
        Some(SurfaceId(m.screen.pieces(m.size()).len() + i))
    }

    fn redraw_indicator(&mut self, output: OutputId) {
        if self.indicator_beside(output) {
            self.redraw_also(On::Popup(output));
        } else if let Some(si) = self.extra_surface(output, Extra::Indicator) {
            self.redraw_also(On::Surface(output, si));
        }
    }

    /// Whether the indicator on monitor `output` hangs from the power
    /// menu's side, on the popup, while the menu is out there: drawn with
    /// the menu, it meets it without a seam, which two surfaces never quite
    /// do. The line over a fullscreen window stays along its edge.
    pub(super) fn indicator_beside(&self, output: OutputId) -> bool {
        self.power_out == Some(output)
            && (self.indicator.as_ref())
                .is_some_and(|s| s.output == output && s.form == Form::Columns)
    }

    /// What the indicator hangs from beside the power menu on monitor
    /// `output`, on the popup: the menu's left side as the menu is drawn
    /// now, over its line, as the frame's edges are, or the monitor's own
    /// right edge while the menu's side has yet to come out past it.
    ///
    /// The side moves as the menu grows out and folds, so the indicator
    /// moves with it rather than jumping to where the menu will rest. Never
    /// further in than the monitor's edge, where it hangs on its own surface:
    /// it stays where it is until the menu's side reaches it, and goes back
    /// to its own surface in the same place once the menu has folded. Along
    /// the edge it keeps the monitor's straight part, whose middle the menu
    /// grows from, so that it never moves along it either, even early in
    /// the opening, while the menu is still shorter than it.
    fn menu_side(&self, output: OutputId) -> Option<Edge> {
        let p = (self.popup.as_ref()).filter(|p| {
            p.spec.parent.0 == output && self.content == Content::Widget(power::NAME)
        })?;
        let m = self.monitors.get(&output)?;
        let right = right_edge(m);
        let look = liquid::Look::new(&m.config, &m.animation());
        let [p0, _] = liquid::drawn_box(&p.edge, &look, &p.pose());
        if p0.x >= right.edge {
            return Some(right);
        }
        Some(Edge {
            side: Side::Left,
            edge: p0.x,
            overlap: m.config.border.ceil(),
            ..right
        })
    }

    /// Asked with every [`App::to_redraw`](engine::App::to_redraw): once
    /// the power menu's side has come out past the monitor's edge, the
    /// popup alone draws the indicator beside it, and the indicator's own
    /// surface goes; once the side is back in, the surface comes back
    /// before the menu has gone.
    pub(super) fn step_beside(&mut self) {
        let carried = self.power_out.filter(|&o| {
            self.indicator_beside(o)
                && (self.monitors.get(&o))
                    .zip(self.menu_side(o))
                    .is_some_and(|(m, side)| side.edge < right_edge(m).edge)
        });
        if carried != self.indicator_carried {
            self.indicator_carried = carried;
            self.reshape = true;
        }
    }

    /// Whether `at` on the popup of monitor `output` is on the indicator
    /// beside the power menu there.
    fn on_beside(&self, output: OutputId, at: (f32, f32)) -> bool {
        self.indicator_beside(output)
            && (self.indicator_place(output))
                .is_some_and(|(s, look, edge)| indicator::within(s, &look, &edge, at))
    }

    /// Whether `at` on the indicator on monitor `output` is on what shows
    /// of it: while it goes back in, the box as far as it is still out, and
    /// otherwise all of its surface. Its surface keeps its size as it
    /// folds, since a surface takes the pointer all over or nowhere, and one
    /// resized at every frame of the fold would flicker; without this, the
    /// pointer coming where the box has already gone would bring it out.
    fn on_shown(&self, output: OutputId, at: (f32, f32)) -> bool {
        match self.indicator_place(output) {
            Some((s, look, edge)) if s.going_back() => indicator::within(s, &look, &edge, at),
            _ => true,
        }
    }

    /// The indicator's box beside the power menu on monitor `output`, as the
    /// popup's input takes it, so that its wheel and clicks reach it there
    /// as on its own surface.
    pub(super) fn indicator_input(&self, output: OutputId) -> Option<(i32, i32, i32, i32)> {
        if !self.indicator_beside(output) {
            return None;
        }
        let (s, look, edge) = self.indicator_place(output)?;
        let [p0, p1] = indicator::bounds(s, &look, &edge);
        let (x0, y0) = (p0.x.floor() as i32, p0.y.floor() as i32);
        Some((x0, y0, p1.x.ceil() as i32 - x0, p1.y.ceil() as i32 - y0))
    }

    /// The monitors that show a fullscreen window, as `covered` has it of
    /// a monitor's name, which only Hyprland tells.
    fn fullscreen_monitors(&self, covered: fn(&str) -> bool) -> Vec<OutputId> {
        let mut ids: Vec<_> = (self.monitors.iter())
            .filter(|(_, m)| (m.output.name.as_deref()).is_some_and(covered))
            .map(|(id, _)| *id)
            .collect();
        ids.sort_by_key(|id| id.0);
        ids
    }

    /// After Hyprland's desktop changed: a monitor whose fullscreen window
    /// came or went gains or loses its edge, and its frame and corners.
    pub(super) fn fullscreen_changed(&mut self) {
        self.app_fullscreen = self.fullscreen_monitors(crate::hyprland::app_fullscreen);
        let fullscreen = self.fullscreen_monitors(crate::hyprland::fullscreen);
        if fullscreen != self.fullscreen {
            let changed: Vec<OutputId> = (fullscreen.iter())
                .chain(&self.fullscreen)
                .filter(|o| fullscreen.contains(o) != self.fullscreen.contains(o))
                .copied()
                .collect();
            self.fullscreen = fullscreen;
            self.reshape = true;
            for output in changed {
                self.redraw_frame(output);
            }
            // An announced hover still out goes at once, without folding
            // back, on a monitor that now shows a window in fullscreen: it
            // is drawn from what its widget shows now, and so said the
            // switch to the window's workspace over the window.
            let over = (self.announced).is_some_and(|a| self.fullscreen.contains(&a.at.output));
            if over && self.announcing() {
                self.close();
                if let Some(p) = &mut self.popup {
                    p.vanish();
                }
            }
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

    /// After the brightness reader read or set a level: a change of a
    /// monitor's brightness already seen, or one tonish made, brings the
    /// indicator out on that monitor, and the meter of the one out moves to
    /// its monitor's. A monitor first found, or one tonish can't set, shows
    /// nothing, as a first reading of the sound doesn't. A step that
    /// starts the reader comes with its first reading, which is why what
    /// tonish set counts from where it set it from.
    pub(super) fn brightness_changed(&mut self) {
        let read: HashMap<String, f32> = (brightness::monitors().into_iter())
            .filter_map(|m| Some((m.name, m.level.ok()?.share())))
            .collect();
        let mut before = std::mem::replace(&mut self.brightness_levels, read);
        for (name, from) in brightness::set_from() {
            before.entry(name).or_insert(from);
        }
        let mut outputs: Vec<OutputId> = self.monitors.keys().copied().collect();
        outputs.sort_by_key(|o| o.0);
        for output in outputs {
            let Some(m) = self.monitors.get(&output) else {
                continue;
            };
            let name = hud::name(&m.output);
            let Some(&was) = before.get(name) else {
                continue;
            };
            let was = self.levels.with_brightness(name, was);
            if let Some(k) = indicator::changed(&was, &self.levels_on(output)) {
                self.show_indicator(Some((k, &was)), Some(output));
            }
        }
        if let Some(output) = (self.indicator.as_ref())
            .filter(|s| !s.gone())
            .map(|s| s.output)
        {
            let levels = self.levels_on(output);
            if let Some(s) = &mut self.indicator
                && s.follow(&levels)
            {
                self.redraw_indicator(output);
            }
        }
    }

    /// The levels as the indicator on monitor `output` shows them: the
    /// sound's, and the monitor's brightness where tonish can set it.
    fn levels_on(&self, output: OutputId) -> Levels {
        let name = (self.monitors.get(&output)).map(|m| hud::name(&m.output));
        match name.and_then(|n| Some((n, *self.brightness_levels.get(n)?))) {
            Some((name, share)) => self.levels.with_brightness(name, share),
            None => self.levels.clone(),
        }
    }

    /// After the settings changed: the indicator that is out takes those of
    /// its monitor. It asks for no frame of its own, since a change of the
    /// settings draws every surface again, which starts its meters moving.
    /// The levels are read again first: a new ceiling makes them other
    /// shares of it, which is no change of a level for it to come out for.
    pub(super) fn retune_indicator(&mut self) {
        self.levels = Levels::read();
        if let Some(s) = &mut self.indicator
            && let Some(m) = self.monitors.get(&s.output)
        {
            s.retune(&self.levels, &m.config, &m.animation());
        }
    }

    /// The indicator out, after a change of a level from the levels before
    /// it, or with none, from the right edge of monitor `on`: where it
    /// shows, still or again, it stays on its monitor, but for the edge or
    /// the brightness of another. A change of a level it doesn't hold, as
    /// the settings switch it off, brings nothing; one it can hold that it
    /// didn't when it came out, such as a brightness found since, brings it
    /// out afresh, holding the level.
    fn show_indicator(&mut self, change: Option<(Kind, &Levels)>, on: Option<OutputId>) {
        let changed = change.map(|(k, _)| k);
        let now = Instant::now();
        if let Some(s) = self.indicator.as_mut()
            && !s.gone()
            && on.is_none_or(|o| o == s.output)
            && changed.is_none_or(|k| s.holds(k))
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
        let look = Look::new(&m.config);
        let levels = self.levels_on(output);
        let kinds = look.kinds(levels.any(), levels.brightness().is_some());
        if kinds.is_empty() || changed.is_some_and(|k| !kinds.contains(&k)) {
            return;
        }
        // The edge is never listed over a fullscreen window, so only a
        // change comes here then.
        let form = match changed {
            Some(_) if self.fullscreen.contains(&output) => match m.config.sound.fullscreen {
                SoundFullscreen::Line => Form::Line,
                SoundFullscreen::Indicator => Form::Columns,
                SoundFullscreen::Nothing => return,
            },
            _ => Form::Columns,
        };
        match changed {
            Some(k) => debug!(monitor = %hud::name(&m.output), kind = ?k, "indicator shown"),
            None => debug!(monitor = %hud::name(&m.output), "indicator from the edge"),
        }
        self.fonts.choose(&m.config.font);
        let columns = look.measure(&mut self.fonts, kinds.len());
        // The edge brings the levels out still, as they are.
        let before = change.map_or(&levels, |(_, before)| before);
        let levels = [before, &levels];
        let width = m.size().0;
        self.indicator = Some(Showing::new(
            output,
            form,
            changed,
            kinds,
            columns,
            width,
            levels,
            now,
            &m.config,
            &m.animation(),
        ));
        self.reshape = true;
    }

    /// Whether the pointer keeps the indicator out: on it, holding one of
    /// its levels' meters, or on the edge that brought it out.
    fn indicator_held(&self) -> bool {
        let Some(s) = &self.indicator else {
            return false;
        };
        s.pointer.is_some()
            || s.held.is_some()
            || self.edge.is_some_and(|e| e.output == s.output && e.brought)
    }

    /// Asked with every [`App::to_redraw`](engine::App::to_redraw): the
    /// edge brings the indicator out once the pointer has rested on it,
    /// and the indicator goes back in once its time is up, unless the
    /// pointer holds it.
    pub(super) fn step_indicator(&mut self) {
        let now = Instant::now();
        if let Some(rest) = self.edge
            && !rest.brought
            && self.edge_due(rest).is_some_and(|due| due <= now)
        {
            self.edge = Some(EdgeRest {
                brought: true,
                ..rest
            });
            // Without a level to hold, it brings nothing out.
            self.show_indicator(None, Some(rest.output));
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

    /// When the rest on the edge brings the indicator out, by the settings
    /// of the monitor it is on, read at every check so that a new delay
    /// counts for a rest already begun; none once that monitor has gone.
    fn edge_due(&self, rest: EdgeRest) -> Option<Instant> {
        let m = self.monitors.get(&rest.output)?;
        Some(rest.since + Duration::from_secs_f32(m.config.sound.edge_delay))
    }

    /// When the edge or the indicator next changes by itself.
    pub(super) fn indicator_due(&self) -> Option<Instant> {
        let rest = (self.edge)
            .filter(|e| !e.brought)
            .and_then(|e| self.edge_due(e));
        let back = (self.indicator.as_ref())
            .filter(|s| !s.going_back() && !self.indicator_held())
            .map(|s| s.until);
        rest.into_iter().chain(back).min()
    }

    /// The indicator, its look, and the edge it hangs from, on monitor
    /// `output`, where it shows: on its own surface, or on the popup beside
    /// the power menu.
    pub(super) fn indicator_place(&self, output: OutputId) -> Option<(&Showing, Look, Edge)> {
        let m = self.monitors.get(&output)?;
        let s = self.indicator.as_ref().filter(|s| s.output == output)?;
        if self.indicator_beside(output) {
            let side = self.menu_side(output)?;
            // One with the menu in the menu's colour once it hangs from the
            // menu's side; at the monitor's edge, as on its own surface.
            let look = match side.edge < right_edge(m).edge {
                true => Look::new(&m.config).on_card(),
                false => Look::new(&m.config),
            };
            return Some((s, look, side));
        }
        let (look, right) = (Look::new(&m.config), right_edge(m));
        let spec = indicator::surface(s, &look, &right);
        let size = (spec.size.0 as f32, spec.size.1 as f32);
        Some((s, look, indicator::surface_edge(size, &right)))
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
        let (form, line_edge) = (s.form, s.line_edge());
        self.fonts.choose(&m.config.font);
        let look = Look::new(&m.config);
        let edge = indicator::surface_edge(paint.size, &right_edge(m));
        let now = Zoned::now();
        let mut pen = Pen {
            fonts: &mut self.fonts,
            theme: &self.theme,
            scale: paint.scale,
            now: &now,
            controls: m.config.controls,
            icons: Symbols::from_config(&m.config),
            shadow: m.config.shadow,
            place: Some(m.place(&indicator::surface(s, &look, &right_edge(m)))),
            pulse: self.pulse.lit(&m.config, paint.time),
        };
        indicator::draw(paint.scene, &mut pen, s, &look, paint.size, &edge);
        // The line is on the overlay layer, the one layer over a fullscreen
        // window, which lies over the corners' surfaces on either layer: it
        // lays the corners over its own ends.
        let corners = m.config.corners;
        if form == Form::Line && corners.radius > 0.0 && !self.bare(out) {
            let screen = m.size();
            let top = match line_edge {
                LineEdge::Bottom => screen.1 - paint.size.1,
                LineEdge::Top => 0.0,
            };
            frame::corners_over(
                paint.scene,
                screen,
                (0.0, top),
                corners.radius,
                paint.scale,
                self.theme.or_surface(corners.color),
            );
        }
    }

    /// Its frame beside the power menu on the popup of monitor `out`, over
    /// the menu's side, stepped to the frame's time first, as on its own
    /// surface.
    pub(super) fn draw_indicator_beside(&mut self, out: OutputId, paint: &mut Paint) {
        let Some((_, look, edge)) = self
            .indicator_place(out)
            .filter(|_| self.indicator_beside(out))
        else {
            return;
        };
        let Some(m) = self.monitors.get(&out) else {
            return;
        };
        let Some(s) = self.indicator.as_mut() else {
            return;
        };
        s.step(paint.time);
        if s.gone() {
            self.indicator = None;
            self.reshape = true;
            return;
        }
        let now = Zoned::now();
        let mut pen = Pen {
            fonts: &mut self.fonts,
            theme: &self.theme,
            scale: paint.scale,
            now: &now,
            controls: m.config.controls,
            icons: Symbols::from_config(&m.config),
            shadow: m.config.shadow,
            place: Some(crate::hang::Place::whole(m.size())),
            pulse: self.pulse.lit(&m.config, paint.time),
        };
        indicator::draw(paint.scene, &mut pen, s, &look, paint.size, &edge);
    }

    /// Whether the indicator moves, for its frames.
    pub(super) fn indicator_moving(&self) -> bool {
        self.indicator.as_ref().is_some_and(Showing::moving)
    }

    /// Whether the indicator beside the power menu on monitor `output`
    /// moves, for the popup's frames.
    pub(super) fn indicator_moving_beside(&self, output: OutputId) -> bool {
        self.indicator_beside(output) && self.indicator_moving()
    }

    /// The pointer is off the indicator, which [`Shell::linger`]s.
    fn indicator_off(&mut self) {
        if let Some(s) = &mut self.indicator {
            s.pointer = None;
        }
        self.linger();
    }

    /// The pointer has gone from the edge or the indicator: unless the
    /// other holds it, the indicator stays [`LINGER`] longer at least.
    fn linger(&mut self) {
        if !self.indicator_held()
            && let Some(s) = &mut self.indicator
        {
            s.until = s.until.max(Instant::now() + LINGER);
        }
    }

    // ── Pointer ──────────────────────────────────────────────────────────────

    /// The pointer moved to `at` on `on`. Returns whether `on` is the edge
    /// or the indicator, which nothing else hears of.
    pub(super) fn indicator_moved(&mut self, on: On, at: (f32, f32)) -> bool {
        if self.indicator_dragged(on, at) {
            return true;
        }
        let output = match on {
            On::Surface(output, _) => output,
            On::Popup(output) if self.on_beside(output, at) => output,
            // Off the indicator beside the power menu, onto the rest of the
            // popup, which hears of the pointer from there on.
            On::Popup(output) => {
                let on_it = (self.indicator.as_ref()).is_some_and(|s| s.pointer.is_some());
                if on_it && self.indicator_beside(output) {
                    self.indicator_off();
                }
                return false;
            }
            On::Window => return false,
        };
        let extra = match on {
            On::Popup(_) => Some(Extra::Indicator),
            On::Surface(..) | On::Window => self.extra(on),
        };
        match extra {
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
            // Where it has already gone as it folds, the pointer is
            // nothing to it, but nothing under it hears of it either.
            Some(Extra::Indicator) if !self.on_shown(output, at) => true,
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

    /// The pointer moved to `at` on `on` while it holds a level's meter on
    /// the indicator: the level follows it, off the indicator too, since a
    /// held button keeps the pointer on the surface it was pressed on.
    /// Returns whether it holds one there.
    fn indicator_dragged(&mut self, on: On, at: (f32, f32)) -> bool {
        let Some((output, kind)) =
            (self.indicator.as_ref()).and_then(|s| s.held.map(|k| (s.output, k)))
        else {
            return false;
        };
        let on_it = match on {
            On::Surface(o, _) => o == output && self.extra(on) == Some(Extra::Indicator),
            On::Popup(o) => o == output && self.indicator_beside(o),
            On::Window => false,
        };
        if on_it && let Some((s, look, edge)) = self.indicator_place(output) {
            indicator::drag(s, &look, &edge, kind, at);
        }
        on_it
    }

    /// The left button went up: a level's meter held on the indicator is
    /// let go. Returns whether one was, which then takes the release.
    pub(super) fn indicator_released(&mut self) -> bool {
        (self.indicator.as_mut()).is_some_and(|s| s.held.take().is_some())
    }

    /// The pointer left `on`: off the edge and the indicator both, the
    /// indicator stays [`LINGER`] longer at least. Off the popup, from the
    /// indicator beside the power menu or not, the popup hears of it too.
    pub(super) fn indicator_left(&mut self, on: On) -> bool {
        match (on, self.extra(on)) {
            (On::Popup(output), _) => {
                if self.indicator_beside(output) {
                    self.indicator_off();
                }
                return false;
            }
            (_, Some(Extra::Edge)) => {
                self.edge = None;
                self.linger();
            }
            (_, Some(Extra::Indicator)) => self.indicator_off(),
            _ => return false,
        }
        true
    }

    /// The wheel over `on`: over a level on the indicator, it turns it.
    pub(super) fn indicator_scrolled(&mut self, on: On, at: (f32, f32), scroll: Scroll) -> bool {
        let (output, extra) = match on {
            On::Surface(output, _) => (output, self.extra(on)),
            On::Popup(output) if self.on_beside(output, at) => (output, Some(Extra::Indicator)),
            On::Popup(_) | On::Window => return false,
        };
        match extra {
            Some(Extra::Indicator) => {
                if let Scroll::Steps(steps) = scroll
                    && steps != 0.0
                    && self.on_shown(output, at)
                    && let Some((s, look, edge)) = self.indicator_place(output)
                {
                    indicator::scroll(s, &look, &edge, at, steps);
                }
                true
            }
            Some(Extra::Edge) => true,
            _ => false,
        }
    }

    /// A press on `on`: on a level's icon on the indicator, it mutes it,
    /// and on its meter, it sets it and holds it. As any other press on
    /// tonish's surfaces, it folds the loose card, but for the power menu
    /// the indicator hangs from beside it.
    pub(super) fn indicator_pressed(&mut self, on: On, at: (f32, f32), button: Button) -> bool {
        // Any press lets a held meter go: where the compositor lost a
        // drag's release, the meter would otherwise stay held for good.
        if let Some(s) = &mut self.indicator {
            s.held = None;
        }
        let (output, extra) = match on {
            On::Surface(output, _) => (output, self.extra(on)),
            On::Popup(output) if self.on_beside(output, at) => (output, Some(Extra::Indicator)),
            On::Popup(_) | On::Window => return false,
        };
        match extra {
            Some(Extra::Indicator | Extra::Edge) => {}
            _ => return false,
        }
        if extra == Some(Extra::Indicator)
            && button == Button::Left
            && self.on_shown(output, at)
            && let Some((s, look, edge)) = self.indicator_place(output)
            && let Some(held) = indicator::press(s, &look, &edge, at)
            && let Some(s) = &mut self.indicator
        {
            s.held = Some(held);
        }
        if self.loose() && !matches!(on, On::Popup(_)) {
            self.close();
        }
        true
    }

    /// Whether a click at `at` on `on`, where it is the indicator, does
    /// something.
    pub(super) fn indicator_pressable(&self, on: On, at: (f32, f32)) -> bool {
        let (output, on_it) = match on {
            On::Surface(output, _) => (output, self.extra(on) == Some(Extra::Indicator)),
            On::Popup(output) => (output, self.on_beside(output, at)),
            On::Window => return false,
        };
        on_it
            && self.on_shown(output, at)
            && (self.indicator_place(output))
                .is_some_and(|(s, look, edge)| indicator::pressable(s, &look, &edge, at))
    }
}
