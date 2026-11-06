use std::path::{Path, PathBuf};

use engine::{Output, Redraw};
use tracing::{debug, info, warn};

use super::{Monitor, Screen, Shell};
use crate::changes::{self, Changes};
use crate::config::{self, Config};
use crate::hud;
use crate::settings;

impl Shell {
    /// The changes file beside the settings, where the settings panel
    /// writes. None with the built-in settings, which have no file.
    pub(super) fn changes_file(&self) -> Option<PathBuf> {
        Some(self.file.as_ref()?.with_file_name(changes::FILE))
    }

    /// The settings `source`, run for `out`, with the panel's changes over
    /// them.
    fn evaluate(&self, source: &str, chunk: &str, out: &Output) -> Result<Config, String> {
        let changes = (!self.changes.is_empty()).then(|| self.changes.luau());
        config::evaluate(source, chunk, out, changes.as_deref())
    }

    /// Runs the settings for a monitor it doesn't know yet.
    pub(super) fn add_monitor(&mut self, out: &Output) {
        let config = match self.evaluate(&self.source, &self.chunk, out) {
            Ok(config) => config,
            // A script that fails for one monitor only, such as one that
            // does arithmetic with a monitor's missing name.
            Err(e) => {
                warn!(monitor = %hud::name(out), "the monitor gets the default settings: {e}");
                Config::default()
            }
        };
        let size = config::scaled(out.size, config.scale);
        let screen = Screen::new(&config, size, &mut self.fonts);
        let monitor = Monitor {
            output: out.clone(),
            config,
            screen,
        };
        self.monitors.insert(out.id, monitor);
        self.retheme(self.monitors.len() > 1);
        // Its widgets' changes, from now on.
        self.tick = None;
        self.follow_widgets();
    }

    /// Has the widgets that gather their figures on threads, the traffic,
    /// the system and the GPU, follow the bars that hold them.
    fn follow_widgets(&self) {
        crate::widgets::net::follow(self.traffic());
        let system = self.holding("system").map(|m| &m.config.system);
        let gpu = self.holding("gpu").map(|m| &m.config.gpu);
        crate::widgets::stats::follow(system, gpu);
    }

    /// The traffic's settings of the first monitor whose bar holds the
    /// traffic widget, or none where none does.
    pub(super) fn traffic(&self) -> Option<&config::Net> {
        self.holding("net").map(|m| &m.config.net)
    }

    /// The first monitor, in the compositor's order, whose bar holds widget
    /// `name`: its settings are those its threads follow.
    pub(super) fn holding(&self, name: &str) -> Option<&Monitor> {
        let mut ids: Vec<_> = self.monitors.keys().copied().collect();
        ids.sort_by_key(|id| id.0);
        let holds = |m: &&Monitor| {
            (m.screen.panels.iter()).any(|p| {
                p.components
                    .iter()
                    .any(|c| c.widget().is_some_and(|w| w.name() == name))
            })
        };
        (ids.iter().map(|id| &self.monitors[id])).find(holds)
    }

    /// A broken file keeps the settings from before instead of stopping the
    /// shell, because editors save half-finished files, and the panels
    /// disappearing mid-edit would be worse than an edit not applying yet.
    /// It has to run for every monitor, so that no monitor is left with the
    /// settings from before while the others take the new ones.
    pub(super) fn reload(&mut self, path: &Path) -> bool {
        if self.changes_file().as_deref() == Some(path) {
            match Changes::read(path) {
                Ok(changes) if changes == self.changes => return false,
                Ok(changes) => self.changes = changes,
                Err(e) => {
                    warn!("keeping the settings panel's changes from before: {e}");
                    return false;
                }
            }
            return self.apply_again(path);
        }
        match config::read(path) {
            Ok(source) => self.apply(source, config::chunk(path), path),
            Err(e) => {
                warn!("keeping the settings from before: {e}");
                false
            }
        }
    }

    /// As [`Shell::apply`], with the script it has, for when only the
    /// settings panel's changes changed.
    fn apply_again(&mut self, file: &Path) -> bool {
        self.apply(self.source.clone(), self.chunk.clone(), file)
    }

    /// The settings `source`, with the panel's changes over them, for every
    /// monitor: kept only if they run for all of them, so that none is
    /// left with the settings from before while the others take the new
    /// ones. Returns whether anything changed, after which the surfaces are
    /// asked for again. `file` is what changed, for the log.
    fn apply(&mut self, source: String, chunk: String, file: &Path) -> bool {
        let mut configs = Vec::new();
        for (id, m) in &self.monitors {
            match self.evaluate(&source, &chunk, &m.output) {
                Ok(config) => configs.push((*id, config)),
                Err(e) => {
                    warn!(monitor = %hud::name(&m.output), "keeping the settings from before: {e}");
                    return false;
                }
            }
        }
        (self.source, self.chunk) = (source, chunk);
        if configs.iter().all(|(id, c)| self.monitors[id].config == *c) {
            debug!(file = %file.display(), "saved without a change");
            return false;
        }
        info!(file = %file.display(), "settings changed");
        // The panel the card hangs from, which keeps its place among the
        // panels, while its surface's place among the surfaces moves with
        // the frame's tiles before it.
        let hung = self.popup.as_ref().and_then(|p| {
            let (output, surface) = p.spec.parent;
            let m = self.monitors.get(&output)?;
            Some((output, m.screen.panel_index(m.size(), surface)?))
        });
        if configs
            .iter()
            .any(|(id, c)| self.monitors[id].config.hud != c.hud)
        {
            self.hud.toggled = None;
        }
        for (id, config) in configs {
            if let Some(m) = self.monitors.get_mut(&id) {
                m.config = config;
                m.screen = Screen::new(&m.config, m.size(), &mut self.fonts);
                self.tick = None;
            }
        }
        self.follow_widgets();
        self.retheme(true);
        // An open card takes the new settings in the middle of its motion,
        // and moves with its panel, or goes with it.
        let hung = hung.and_then(|(output, i)| {
            let m = self.monitors.get(&output)?;
            Some((output, m.screen.panel_surface(m.size(), i)?))
        });
        // The settings as a panel at the font's size now, which settings
        // covering the monitor go back to, and which a panel grows or
        // shrinks to.
        let showing = self.content == super::Content::Settings;
        let panel = hung.map(|(output, _)| self.settings_size(output));
        let size = (self.popup.as_ref())
            .zip(panel)
            .map(|(p, panel)| if p.covers() || showing { panel } else { p.size });
        let place = hung
            .zip(size)
            .and_then(|((output, surface), size)| self.place(output, surface, size));
        match (&mut self.popup, place) {
            (Some(p), Some(place)) => {
                let m = &self.monitors[&place.spec.parent.0];
                p.anim = m.config.animation;
                p.spec.parent = place.spec.parent;
                p.spec.parent_at = place.spec.parent_at;
                if let Some(panel) = panel.filter(|&s| showing && !p.covers() && p.size != s) {
                    p.resize(panel, place.docks, place.bar, None);
                } else {
                    p.reframe(place.docks, place.bar);
                }
                // The monitor's size in tonish's pixels changes with the
                // scale, and the card covering it keeps the old one.
                if p.covers() {
                    p.cover(m.size(), m.config.corners.radius);
                }
            }
            (Some(_), None) => self.popup = None,
            (None, _) => {}
        }
        // A change that leaves a surface its size, such as of the radius
        // alone, brings no configure to draw it again.
        self.redraw = Redraw::Everything;
        true
    }

    /// Sets what the settings panel changed.
    pub(super) fn set(&mut self, change: Vec<(&'static str, changes::Value)>) {
        for (path, value) in change {
            self.changes.set(path, value);
        }
        self.keep();
    }

    /// Drops what the settings panel set for `paths`, and inside each, with
    /// one write of the file.
    fn unset(&mut self, paths: &[&str]) {
        for path in paths {
            self.changes.unset(path);
        }
        self.keep();
    }

    /// Writes what the settings panel changed beside the settings, and
    /// applies it at once, rather than when the write comes back as a change
    /// of the file. The engine asks for the surfaces again, as after any
    /// change.
    fn keep(&mut self) {
        if let Some(file) = self.changes_file()
            && let Err(e) = self.changes.write(&file)
        {
            warn!(file = %file.display(), "cannot keep the settings panel's changes: {e}");
        }
        let file = self
            .changes_file()
            .unwrap_or_else(|| PathBuf::from(changes::FILE));
        if self.apply_again(&file) {
            self.reshape = true;
        }
    }

    /// What the settings panel asks for, at a press or a key.
    pub(super) fn respond(&mut self, response: settings::Response) {
        match response {
            settings::Response::Nothing => {}
            settings::Response::Redraw => self.draw_popup_again(),
            settings::Response::Close => self.close(),
            settings::Response::Change(change) => {
                // The About page's switches hold while tonish runs, as the
                // command line's do, and go to no file.
                let (session, change): (Vec<_>, Vec<_>) = change
                    .into_iter()
                    .partition(|(p, _)| p.starts_with("session."));
                for (path, value) in session {
                    let on = value == changes::Value::Bool(true);
                    match path {
                        "session.draw_always" => crate::about::set_draw_always(on),
                        "session.cpu_only" => crate::about::set_cpu_only(on),
                        _ => {}
                    }
                    self.draw_popup_again();
                }
                if !change.is_empty() {
                    self.set(change);
                }
            }
            settings::Response::Unset(paths) => self.unset(&paths),
            settings::Response::Full(_) => self.fill(),
        }
    }
}
