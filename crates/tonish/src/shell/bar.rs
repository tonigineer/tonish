use std::time::{Duration, Instant};

use engine::{On, OutputId, SurfaceId};
use jiff::Zoned;

use super::{Content, Piece, Shell, Spot};
use crate::ipc::Action;
use crate::panel::Component;
use crate::widgets::launcher;

impl Shell {
    /// Works out when a widget next shows something else by itself, and
    /// with `redraw`, as when the last such change is due, draws again every
    /// surface such a widget is on.
    pub(super) fn tick(&mut self, redraw: bool) {
        let now = Zoned::now();
        let mut soonest: Option<Duration> = None;
        let mut ons = Vec::new();
        for (id, m) in &self.monitors {
            for (i, piece) in m.screen.pieces(m.size()).iter().enumerate() {
                let Piece::Panel(p) = piece else {
                    continue;
                };
                for w in p.shown_components().filter_map(Component::widget) {
                    if let Some(d) = w.next_change(&now) {
                        soonest = Some(soonest.map_or(d, |s| s.min(d)));
                        ons.push(On::Surface(*id, SurfaceId(i)));
                    }
                }
            }
        }
        // They show widgets' panels, or the bars with their widgets.
        for p in (self.others.iter().map(|o| &o.card)).chain(&self.popup) {
            let on = On::Popup(p.spec.parent.0);
            if !ons.contains(&on) {
                ons.push(on);
            }
        }
        // The settings' switch for Do not disturb, whose end no widget wakes
        // for without the bell on a bar. The end, read then, nudges the
        // shell, which draws the window again.
        if let Some(d) = self.switch_ends_in(&now) {
            soonest = Some(soonest.map_or(d, |s| s.min(d)));
        }
        self.tick = soonest.map(|d| Instant::now() + d);
        if redraw {
            for on in ons {
                self.redraw_also(on);
            }
            // A hover's parts come with the readings, as the busiest process
            // does once the system's details are read, and a badge kept at
            // the size it opened at would cut them.
            if let Content::Hover(name) = self.content {
                self.hover_changed(name);
            }
        }
    }

    /// A press of `button` at `at` on a bar, which the widget under it may
    /// answer itself, as the tray does for each of its icons. Returns
    /// whether it did, and nothing else is to happen.
    pub(super) fn press_bar(
        &mut self,
        output: OutputId,
        surface: SurfaceId,
        at: (f32, f32),
        button: engine::Button,
    ) -> bool {
        let Some((name, _, spot)) = self.widget_at(output, surface, at) else {
            return false;
        };
        let Some(m) = self.monitors.get(&output) else {
            return false;
        };
        let along = match m.config.bar.orientation {
            crate::panel::Orientation::Horizontal => at.0 - spot.middle.0,
            crate::panel::Orientation::Vertical => at.1 - spot.middle.1,
        };
        let Some(press) = m.widget(surface, name).map(|w| w.press_bar(along, button)) else {
            return false;
        };
        match press {
            crate::widgets::BarPress::Usual => return false,
            crate::widgets::BarPress::Done => {
                if self.loose() {
                    self.close();
                }
            }
            crate::widgets::BarPress::Redraw => {
                if self.loose() {
                    self.close();
                }
                self.redraw_bar(output, surface);
            }
            crate::widgets::BarPress::Close => {
                if self.shows(Content::Widget(name)) {
                    self.close();
                }
            }
            crate::widgets::BarPress::Hold => self.hold(output, surface, name),
            crate::widgets::BarPress::Toggle => {
                if self.loose() {
                    self.close();
                }
                self.toggle_switch(name);
            }
            crate::widgets::BarPress::Settings => {
                if self.loose() {
                    self.close();
                }
                self.open_window_at(Some(output), name);
            }
            crate::widgets::BarPress::Panel => {
                let size = (self.monitors.get(&output))
                    .and_then(|m| m.widget(surface, name))
                    .map_or((0.0, 0.0), |w| w.panel_size());
                self.open(name, size, spot);
            }
        }
        true
    }

    /// The bar that is surface `surface` of monitor `output` draws again,
    /// on the popup too while a card hanging from it has the popup draw it.
    pub(super) fn redraw_bar(&mut self, output: OutputId, surface: SurfaceId) {
        self.redraw_also(On::Surface(output, surface));
        if self.carried(output, surface) {
            self.redraw_also(On::Popup(output));
        }
    }

    /// Whether a widget is in motion on a bar the popup of monitor `output`
    /// draws in its place.
    pub(super) fn carried_moving(&self, output: OutputId) -> bool {
        (self.carrying.iter())
            .any(|&(o, s)| o == output && self.carried(o, s) && self.widgets_moving(o, s))
    }

    /// Whether a widget on the bar that is surface `surface` of monitor
    /// `output` is in motion.
    pub(super) fn widgets_moving(&self, output: OutputId, surface: SurfaceId) -> bool {
        launcher::on_monitor(output);
        (self.monitors.get(&output))
            .and_then(|m| m.panel(surface))
            .is_some_and(|p| p.shown_components().any(Component::moving))
    }

    /// Every bar that holds widget `name` draws again, and its panel or its
    /// hover, where either shows.
    pub(super) fn redraw_widget(&mut self, name: &'static str) {
        let mut ons = Vec::new();
        for (id, m) in &self.monitors {
            for (i, piece) in m.screen.pieces(m.size()).iter().enumerate() {
                let Piece::Panel(p) = piece else {
                    continue;
                };
                if (p.components.iter().filter_map(Component::widget)).any(|w| w.name() == name) {
                    ons.push(On::Surface(*id, SurfaceId(i)));
                }
            }
        }
        for on in ons {
            self.redraw_also(on);
        }
        if self.content == Content::Widget(name) {
            self.draw_popup_again();
        }
        if self.content == Content::Hover(name) {
            self.hover_changed(name);
        }
    }

    /// The widget named `name` on the bar, on the monitor the pointer was
    /// last on, or else on the first: its panel's surface, and its middle
    /// on that surface.
    pub(super) fn find_widget(&self, name: &str) -> Option<Spot> {
        // The monitor the compositor has the focus on, where it says which,
        // as a key that opens the launcher is pressed there; else the one
        // the pointer is on.
        let focused = crate::hyprland::focused_monitor();
        let mut ids: Vec<_> = self.monitors.keys().copied().collect();
        ids.sort_by_key(|id| {
            let name = self.monitors[id].output.name.as_deref();
            let on_focus = focused.is_some() && name == focused.as_deref();
            (!on_focus, Some(*id) != self.pointer_on, id.0)
        });
        ids.into_iter().find_map(|id| self.widget_on(id, name))
    }

    /// The widget named `name` on monitor `output`'s bar, where it holds
    /// one.
    pub(super) fn widget_on(&self, output: OutputId, name: &str) -> Option<Spot> {
        let m = self.monitors.get(&output)?;
        let size = m.size();
        let pieces = m.screen.pieces(size);
        pieces.iter().enumerate().find_map(|(i, piece)| {
            let Piece::Panel(p) = piece else {
                return None;
            };
            let k =
                (p.components.iter()).position(|c| c.widget().is_some_and(|w| w.name() == name))?;
            Some(Spot {
                output,
                surface: SurfaceId(i),
                middle: p.middle(k, p.size(size)),
            })
        })
    }

    /// Where a message opens the panel of the widget named `name` on monitor
    /// `output`, and how large: from the widget on that monitor's bar, or
    /// from the middle of that bar where it holds none, as one of
    /// [`Screen::unheld`](super::Screen::unheld).
    pub(super) fn message_spot(&self, output: OutputId, name: &str) -> Option<(Spot, (f32, f32))> {
        let m = self.monitors.get(&output)?;
        let at = self.widget_on(output, name).or_else(|| {
            let surface = m.screen.panel_surface(m.size(), 0)?;
            let (w, h) = m.panel(surface)?.size(m.size());
            Some(Spot {
                output,
                surface,
                middle: (w / 2.0, h / 2.0),
            })
        })?;
        let size = m.panel_widget(at.surface, name)?.panel_size();
        Some((at, size))
    }

    /// Where a message to the widget named `name` opens its panel: from the
    /// widget, as [`Shell::find_widget`] finds it, or where no bar holds it,
    /// from the focused monitor's bar, as [`Shell::message_spot`] has it.
    pub(super) fn find_panel(&self, name: &str) -> Option<Spot> {
        self.find_widget(name).or_else(|| {
            let (at, _) = self.message_spot(self.focused_monitor()?, name)?;
            Some(at)
        })
    }

    /// The widget at `at` on surface `surface` of monitor `output`, with
    /// its panel's size, and its middle on the surface.
    pub(super) fn widget_at(
        &self,
        output: OutputId,
        surface: SurfaceId,
        at: (f32, f32),
    ) -> Option<(&'static str, (f32, f32), Spot)> {
        launcher::on_monitor(output);
        let m = self.monitors.get(&output)?;
        let p = m.panel(surface)?;
        let surface_size = p.size(m.size());
        let k = p.component_at(at, surface_size)?;
        let w = p.components[k].widget()?;
        let middle = p.middle(k, surface_size);
        Some((
            w.name(),
            w.panel_size(),
            Spot {
                output,
                surface,
                middle,
            },
        ))
    }

    pub(super) fn without_panel(&self, output: OutputId, surface: SurfaceId, name: &str) -> bool {
        (self.monitor(output))
            .and_then(|m| m.widget(surface, name))
            .is_some_and(|w| !w.has_panel())
    }

    pub(super) fn pointer_moved(&mut self, on: On) {
        self.pointer_on = match on {
            On::Surface(output, _) => Some(output),
            On::Popup(output) => Some(output),
            On::Window => self.window_output(),
        };
    }

    /// The answer to a message to the widget named `name`.
    pub(super) fn widget_message(&mut self, name: &'static str, action: Action) -> String {
        let found = self.find_panel(name).and_then(|at| {
            let w = self.monitor(at.output)?.panel_widget(at.surface, name)?;
            let panel = w.has_panel().then(|| w.panel_size());
            Some((at, panel, w.show(&Zoned::now())))
        });
        let Some((at, panel, shows)) = found else {
            return format!("error: there is no {name} on the bar");
        };
        let panel = match (action, panel) {
            (Action::Show, _) => return shows,
            (_, None) => return format!("error: the {name} on the bar has no panel"),
            (_, Some(panel)) => panel,
        };
        self.panel_message(name, action, panel, at)
    }

    /// The answer to a message that opens, closes or toggles the panel,
    /// `size` large, of the widget named `name`, hanging from `at`.
    pub(super) fn panel_message(
        &mut self,
        name: &'static str,
        action: Action,
        size: (f32, f32),
        at: Spot,
    ) -> String {
        // A panel waiting for its bar to come out is as good as open, and
        // closing it keeps it from opening, as a key pressed twice asks.
        if self.waits_for_bar(name) {
            return match action {
                Action::Show | Action::Open => "ok",
                Action::Close => {
                    self.stop_waiting(name);
                    "ok"
                }
                Action::Toggle => {
                    self.stop_waiting(name);
                    "closed"
                }
            }
            .into();
        }
        let showing = self.shows(Content::Widget(name));
        // A message nearly always comes from a key binding, with the pointer
        // wherever it was: away from the panel, it would fold it after
        // `panel.close_after`, as it does a panel the pointer left.
        if matches!(action, Action::Open | Action::Toggle) && !showing {
            self.from_key = true;
        }
        match action {
            Action::Open if !showing => self.open(name, size, at),
            Action::Close if showing => self.close(),
            Action::Toggle if showing => {
                self.close();
                return "closed".into();
            }
            Action::Toggle => {
                self.open(name, size, at);
                return "opened".into();
            }
            Action::Show | Action::Open | Action::Close => {}
        }
        "ok".into()
    }
}
