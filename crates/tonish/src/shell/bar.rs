use std::time::{Duration, Instant};

use engine::{On, OutputId, SurfaceId};
use jiff::Zoned;
use tracing::{info, warn};

use super::{Content, Piece, Shell, Spot};
use crate::ipc::Action;
use crate::panel::Component;
use crate::widgets::Switch;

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
                for w in p.components.iter().filter_map(Component::widget) {
                    if let Some(d) = w.next_change(&now) {
                        soonest = Some(soonest.map_or(d, |s| s.min(d)));
                        ons.push(On::Surface(*id, SurfaceId(i)));
                    }
                }
            }
        }
        // It shows a widget's panel, or the bar with its widgets.
        if self.popup.is_some() {
            ons.push(On::Popup);
        }
        self.tick = soonest.map(|d| Instant::now() + d);
        if redraw {
            for on in ons {
                self.redraw_also(on);
            }
        }
    }

    /// The widget named `name` on the bar, on the monitor the pointer was
    /// last on, or else on the first: its panel's surface, and its middle
    /// on that surface.
    pub(super) fn find_widget(&self, name: &str) -> Option<Spot> {
        let mut ids: Vec<_> = self.monitors.keys().copied().collect();
        ids.sort_by_key(|id| (Some(*id) != self.pointer_on, id.0));
        ids.into_iter().find_map(|id| {
            let m = &self.monitors[&id];
            let size = m.size();
            let pieces = m.screen.pieces(size);
            pieces.iter().enumerate().find_map(|(i, piece)| {
                let Piece::Panel(p) = piece else {
                    return None;
                };
                let k = (p.components.iter())
                    .position(|c| c.widget().is_some_and(|w| w.name() == name))?;
                Some(Spot {
                    output: id,
                    surface: SurfaceId(i),
                    middle: p.middle(k, p.size(size)),
                })
            })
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

    pub(super) fn switch_at(
        &self,
        output: OutputId,
        surface: SurfaceId,
        at: (f32, f32),
    ) -> Option<&Switch> {
        let m = self.monitors.get(&output)?;
        let p = m.panel(surface)?;
        match &p.components[p.component_at(at, p.size(m.size()))?] {
            Component::Switch(s) => Some(s),
            _ => None,
        }
    }

    /// A command that fails at once leaves tonish running, so that a
    /// misspelt one doesn't leave the desktop without a shell, and the click
    /// closes a card as any other click on the bar does.
    pub(super) fn switch(&mut self, output: OutputId, surface: SurfaceId, at: (f32, f32)) {
        let Some(switch) = self.switch_at(output, surface, at) else {
            return;
        };
        let command = switch.command().to_owned();
        match switch.run() {
            Ok(()) => {
                info!(command = %command, "switched");
                self.quit = true;
            }
            Err(e) => {
                warn!(command = %command, "the switch's command failed, so tonish stays: {e}");
                self.close();
            }
        }
    }

    pub(super) fn pointer_moved(&mut self, on: On) {
        self.pointer_on = match on {
            On::Surface(output, _) => Some(output),
            On::Popup => self.popup.as_ref().map(|p| p.spec.parent.0),
        };
    }

    /// The answer to a message to the widget named `name`.
    pub(super) fn widget_message(&mut self, name: &'static str, action: Action) -> String {
        let found = self.find_widget(name).and_then(|at| {
            let w = self.monitor(at.output)?.widget(at.surface, name)?;
            Some((at, w.panel_size(), w.show(&Zoned::now())))
        });
        let Some((at, panel, shows)) = found else {
            return format!("error: there is no {name} on the bar");
        };
        let showing = self.shows(Content::Widget(name));
        match action {
            Action::Show => return shows,
            Action::Open if !showing => self.open(name, panel, at),
            Action::Close if showing => self.close(),
            Action::Toggle if showing => {
                self.close();
                return "closed".into();
            }
            Action::Toggle => {
                self.open(name, panel, at);
                return "opened".into();
            }
            Action::Open | Action::Close => {}
        }
        "ok".into()
    }
}
