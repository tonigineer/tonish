//! The layout widget's changes, which the shell tells from Hyprland's
//! readings, as Hyprland posts no event as a workspace's layout changes,
//! and its tab under the bar, as `indicator.rs` does for the sound's
//! indicator.

use std::collections::HashMap;
use std::time::Instant;

use engine::{On, OutputId, Paint, SurfaceSpec};
use jiff::Zoned;
use tracing::debug;

use super::{Extra, Shell, Spot};
use crate::hud;
use crate::hyprland;
use crate::icons::symbols::Symbols;
use crate::ipc::Message;
use crate::panel::{Component, Panel};
use crate::widgets::Pen;
use crate::widgets::layout::tab::{self, Hang, Look, Tab};
use crate::widgets::layout::{Layout, NAME};

/// The command line's row of `layout` where tonish runs in no Hyprland, by
/// its line, with why, as [`Shell::layout_message`] refuses. Hyprland is
/// followed from the first monitor on wherever it runs, so one not
/// followed by the time the line opens isn't there.
pub(super) fn barred() -> Option<(String, String)> {
    (!hyprland::present()).then(|| (Message::Layout.line(), "Hyprland isn't running".to_owned()))
}

impl Shell {
    /// After Hyprland's desktop changed: on each monitor whose layout in
    /// view is another than at the last reading, at a toggle or on a switch
    /// to a workspace that tiles another way, the layout widgets on its
    /// bar hear from which, and announce the change. A monitor's first
    /// reading changes nothing.
    pub(super) fn layouts_changed(&mut self) {
        let Some(d) = hyprland::desktop() else {
            return;
        };
        let now: HashMap<String, String> = (d.monitors.iter())
            .filter_map(|m| Some((m.name.clone(), d.layout(&m.name)?.to_owned())))
            .collect();
        let before = std::mem::replace(&mut self.layouts, now);
        let changed: Vec<(String, String)> = (self.layouts.iter())
            .filter_map(|(monitor, layout)| {
                let was = before.get(monitor).filter(|was| *was != layout)?;
                debug!(monitor = %monitor, from = %was, to = %layout, "layout changed");
                Some((monitor.clone(), was.clone()))
            })
            .collect();
        for (monitor, was) in changed {
            let Some(id) = self.named(&monitor) else {
                continue;
            };
            let m = &self.monitors[&id];
            if !m.config.layout.announce {
                continue;
            }
            let mut held = false;
            for c in m.screen.panels.iter().flat_map(|p| &p.components) {
                if let Component::Layout(l) = c {
                    l.changed_from(&was);
                    held = true;
                }
            }
            if held {
                self.announce(id, NAME);
            }
        }
    }

    /// The layout widget on monitor `output`'s bar, the first where it
    /// holds more than one, and where it is.
    fn layout_on(&self, output: OutputId) -> Option<(Spot, &Layout)> {
        let at = self.widget_on(output, NAME)?;
        let panel = self.monitors.get(&output)?.panel(at.surface)?;
        let layout = (panel.components.iter()).find_map(|c| match c {
            Component::Layout(l) => Some(l),
            _ => None,
        })?;
        Some((at, layout))
    }

    /// After Hyprland's desktop or the settings changed: the tab comes out
    /// on each monitor whose layout widget has columns out of view to show,
    /// and goes back into the bar where it has none. On a bar that holds no
    /// layout widget any more, it has nowhere to go back into, and goes at
    /// once.
    pub(super) fn tabs_changed(&mut self) {
        let mut ids: Vec<_> = self.monitors.keys().copied().collect();
        ids.sort_by_key(|id| id.0);
        for id in ids {
            let (held, columns) = match self.layout_on(id) {
                Some((_, l)) => (true, l.tab_columns()),
                None => (false, None),
            };
            match (self.tabs.get_mut(&id), columns) {
                (Some(_), _) if !held => {
                    self.tabs.remove(&id);
                    self.reshape = true;
                }
                (Some(t), Some(c)) => {
                    let dashes = t.dashes();
                    if t.show(c) {
                        // More dashes make the tab and its surface longer.
                        self.reshape |= t.dashes() != dashes;
                        self.redraw_tab(id);
                    }
                }
                (Some(t), None) => {
                    if t.back() {
                        self.redraw_tab(id);
                    }
                }
                (None, Some(c)) => {
                    let m = &self.monitors[&id];
                    debug!(monitor = %hud::name(&m.output), "layout tab shown");
                    self.tabs.insert(id, Tab::new(c, &m.animation()));
                    self.reshape = true;
                }
                (None, None) => {}
            }
        }
    }

    fn redraw_tab(&mut self, output: OutputId) {
        if let Some(si) = self.extra_surface(output, Extra::Tab) {
            self.redraw_also(On::Surface(output, si));
        }
    }

    /// Whether monitor `output` lists the tab's surface: while it shows,
    /// under a layout widget on the bar.
    pub(super) fn tab_listed(&self, output: OutputId) -> bool {
        self.tabs.contains_key(&output) && self.layout_on(output).is_some()
    }

    /// The tab on monitor `output`, its look, where it hangs, and the panel
    /// it hangs from, while it is listed.
    fn tab_place(&self, output: OutputId) -> Option<(&Tab, Look, Hang, &Panel)> {
        let t = self.tabs.get(&output)?;
        let (at, layout) = self.layout_on(output)?;
        let m = self.monitors.get(&output)?;
        let look = Look::new(&m.config, layout, t);
        let place = self.place(output, at.surface, look.size())?;
        let edge = place.docks[0].edge;
        let (x, y) = place.spec.parent_at;
        let (widget, _) = edge.local((x as f32 + at.middle.0, y as f32 + at.middle.1));
        Some((
            t,
            look,
            Hang::new(edge, widget, &look),
            m.panel(at.surface)?,
        ))
    }

    pub(super) fn tab_spec(&self, output: OutputId) -> SurfaceSpec {
        let (_, look, hang, _) =
            (self.tab_place(output)).expect("the tab is listed only where it hangs");
        tab::surface(&look, &hang)
    }

    /// Its frame, stepped to the frame's time first. Once it has gone back
    /// into the bar, its surface goes.
    pub(super) fn draw_tab(&mut self, out: OutputId, paint: &mut Paint) {
        let Some(t) = self.tabs.get_mut(&out) else {
            return;
        };
        t.step(paint.time);
        if t.gone() {
            self.tabs.remove(&out);
            self.reshape = true;
            return;
        }
        let Some((_, look, hang, panel)) = self.tab_place(out) else {
            return;
        };
        // The colour of the bar it hangs from: the frame's, where the bar
        // is a part of the frame.
        let frame = panel.frame.filter(|_| panel.merges());
        let fill = frame.map_or(self.theme.surface, |f| self.theme.or_surface(f.color));
        let m = &self.monitors[&out];
        let now = Zoned::now();
        let pen = Pen {
            fonts: &mut self.fonts,
            theme: &self.theme,
            scale: paint.scale,
            now: &now,
            controls: m.config.controls,
            icons: Symbols::from_config(&m.config),
            shadow: m.config.shadow,
            place: Some(m.place(&tab::surface(&look, &hang))),
            pulse: self.pulse.lit(&m.config, paint.time),
        };
        let t = &self.tabs[&out];
        tab::draw(paint.scene, &pen, t, &look, &hang, paint.size, fill);
    }

    /// Whether the tab on monitor `output` moves, for its frames.
    pub(super) fn tab_moving(&self, output: OutputId) -> bool {
        self.tabs.get(&output).is_some_and(Tab::moving)
    }

    /// The answer to `tonish msg layout`: the focused monitor's layout,
    /// from Hyprland read again at once, which also brings out the change
    /// that Hyprland didn't tell.
    pub(super) fn layout_message(&mut self) -> String {
        let start = Instant::now();
        hyprland::refresh();
        debug!(took = ?start.elapsed(), "layout read on request");
        let Some(d) = hyprland::desktop() else {
            return "error: no Hyprland".into();
        };
        match d.focused().and_then(|m| d.layout(&m.name)) {
            Some(layout) => layout.to_owned(),
            None => "error: Hyprland names no layout".into(),
        }
    }
}
