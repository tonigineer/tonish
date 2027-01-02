use std::collections::HashMap;
use std::path::{Path, PathBuf};

use engine::{Output, OutputId, Redraw};
use tracing::{debug, info, warn};

use super::{Content, Monitor, Screen, Shell};
use crate::changes::{self, Changes};
use crate::config::{self, Config};
use crate::hud;
use crate::liquid;
use crate::profiles::{self, Profiles};

/// Where open cards hang, by their ids, as [`Shell::hangs`] records it: the
/// monitor and the panel's place among its panels, or `None` for a card
/// that hangs from no panel.
pub(super) struct Hangs(HashMap<u64, Option<(OutputId, usize)>>);

impl Shell {
    /// The changes file beside the settings, where the settings' window
    /// writes. None with the built-in settings, which have no file.
    pub(super) fn changes_file(&self) -> Option<PathBuf> {
        Some(self.file.as_ref()?.with_file_name(changes::FILE))
    }

    /// The settings `source`, run for `out` in the active profile, with its
    /// changes over them.
    fn evaluate(&self, source: &str, chunk: &str, out: &Output) -> Result<Config, String> {
        let changes = (!self.changes.is_empty()).then(|| self.changes.luau());
        let profile = (self.profiles.as_ref()).map_or(profiles::DEFAULT, Profiles::active);
        config::evaluate(source, chunk, out, profile, changes.as_deref())
    }

    /// Runs the settings for a monitor, one it doesn't know yet or one that
    /// changed, in place of what they made of it before.
    pub(super) fn add_monitor(&mut self, out: &Output) {
        // Before the bar, whose workspaces and focused monitor it tells.
        crate::hyprland::start();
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
        let mut screen = Screen::new(&config, size, super::own_scale(out), &mut self.fonts);
        screen.on_monitor(out.name.as_deref().unwrap_or_default());
        let monitor = Monitor {
            output: out.clone(),
            config,
            screen,
        };
        self.monitors.insert(out.id, monitor);
        // A monitor's bar made again keeps how far it has thinned, and a
        // new one's hides at once where its window is maximised already.
        self.thin(out.id);
        self.maximised_changed();
        self.monitors_changed();
        self.retheme(self.monitors.len() > 1);
        // Its widgets' changes, from now on.
        self.tick = None;
        self.follow_widgets();
    }

    /// Forgets a monitor that went away: its bar no longer holds widgets
    /// for their readers to follow, nor is a message's widget found on it.
    pub(super) fn remove_monitor(&mut self, id: OutputId) {
        // Before the monitor goes, whose widget is told to let go: the
        // button may go up on no surface of tonish's at all.
        if self.holding.is_some_and(|h| h.on(id)) {
            self.end_hold();
        }
        if self.monitors.remove(&id).is_none() {
            return;
        }
        if self.pointer_on == Some(id) {
            self.pointer_on = None;
        }
        // Drawn nowhere, it would never step back in, and hold every change
        // after it to a monitor that is gone.
        if self.indicator.as_ref().is_some_and(|s| s.output == id) {
            self.indicator = None;
        }
        if self.edge.is_some_and(|e| e.output == id) {
            self.edge = None;
        }
        self.tabs.remove(&id);
        self.hiding.remove(&id);
        if let Some(c) = self.column.take_if(|c| c.output == id) {
            c.ids()
                .into_iter()
                .for_each(crate::widgets::notifications::server::shelve);
        }
        self.monitors_changed();
        // The first monitor's settings choose the scheme.
        self.retheme(true);
        self.follow_widgets();
    }

    /// The OS panel's list of monitors, after one came or went.
    fn monitors_changed(&self) {
        let mut ids: Vec<_> = self.monitors.keys().copied().collect();
        ids.sort_by_key(|id| id.0);
        let rows = ids
            .iter()
            .map(|id| crate::widgets::os::monitor_row(&self.monitors[id].output));
        crate::widgets::os::set_monitors(rows.collect());
    }

    /// Runs the settings again for a monitor that changed size, scale or
    /// mode, since they may follow it through the `monitor` table, and
    /// hangs its open cards again from where their panels are now.
    pub(super) fn change_monitor(&mut self, out: &Output) {
        let hangs = self.hangs(Some(out.id));
        self.add_monitor(out);
        self.rehang_cards(hangs);
        // As after a change of the settings, a surface that keeps its size
        // gets no configure to draw it again.
        self.redraw = Redraw::Everything;
    }

    /// Has the widgets that gather their figures on threads follow the
    /// bars that hold them and the panels of those no bar holds, as
    /// [`Shell::wanting`] has them, and the sound the indicator too, so that
    /// a reader nothing needs rests; and the game mode its settings.
    fn follow_widgets(&mut self) {
        self.follow_readers();
        self.follow_gamemode();
    }

    fn follow_readers(&mut self) {
        use crate::widgets::{
            bluetooth, brightness, network, notifications, nzxt, player, sound, tray, updates,
        };
        crate::widgets::net::follow(self.traffic());
        let system = self.wanting("system").map(|m| &m.config.system);
        let gpu = self.wanting("gpu").map(|m| &m.config.gpu);
        let disks = self.wanting(crate::widgets::stats::DISKS);
        crate::widgets::stats::follow(system, gpu, disks.map(|m| &m.config.disks));
        // The faces on the bar want what each app plays, while the
        // indicator wants the devices' volumes alone, which takes no
        // `parec` for every stream.
        let mut ids: Vec<_> = self.monitors.keys().collect();
        ids.sort_by_key(|id| id.0);
        let indicator = (ids.iter())
            .map(|id| &self.monitors[id])
            .find(|m| m.config.sound.indicator);
        let holding = self.wanting(sound::NAME);
        sound::follow(match holding {
            Some(_) => sound::Want::Levels,
            None if indicator.is_some() => sound::Want::Volumes,
            None => sound::Want::Nothing,
        });
        // As the reader is chosen, the settings of the bar that holds the
        // widget, or else of the first monitor with the indicator.
        if let Some(m) = holding.or(indicator) {
            sound::ceilings(&m.config.sound.ceilings);
        }
        network::follow(self.wanting(network::NAME).map(|m| &m.config.network));
        bluetooth::follow(self.wanting(bluetooth::NAME).is_some());
        player::follow(self.wanting(player::NAME).is_some());
        // The lights stand still on battery, with the widget or without.
        let battery = self.wanting(crate::widgets::battery::NAME).is_some();
        crate::widgets::battery::follow(battery || self.light_reads_battery());
        // Without the widget, the presets by the first monitor's settings,
        // as the game mode follows them: the devices are one per machine.
        let first = ids.first().map(|id| &self.monitors[id]);
        let follow = |m: &Monitor| {
            Box::new(nzxt::Follow {
                nzxt: m.config.nzxt.clone(),
                modes: m.config.powermode.nzxt,
            })
        };
        nzxt::follow(match (self.wanting(nzxt::NAME), first) {
            (Some(m), _) => nzxt::Want::Readings(follow(m)),
            (None, Some(m)) if m.config.nzxt.control => nzxt::Want::Presets(follow(m)),
            _ => nzxt::Want::Nothing,
        });
        self.follow_power_mode();
        self.follow_gamemoded();
        tray::follow(self.wanting(tray::NAME).is_some());
        // Every monitor, whether a bar holds the widget or not, as a message
        // opens the panel on any.
        let names = (self.monitors.values()).map(|m| crate::hud::name(&m.output).to_owned());
        brightness::follow(self.wanting(brightness::NAME).is_some(), names.collect());
        updates::follow(self.wanting(updates::NAME).map(|m| &m.config.updates));
        // Whether or not a bar holds the bell, as the notifications come
        // out of a bar without one too: by the first monitor's settings.
        if let Some(m) = ids.first().map(|id| &self.monitors[id]) {
            let n = &m.config.notifications;
            let dirs = crate::xdg::data_folders();
            let sound = notifications::sound::playable(&n.sound, &dirs).is_some();
            notifications::follow(n.serve, n.history as usize, sound);
            notifications::follow_hours(&n.dnd.hours);
            self.last_low = n.low;
            self.plan_quiet();
        }
    }

    /// Follows power-profiles-daemon while the power mode's widget or the
    /// NZXT widget is wanted, or the NZXT thread found a device, which runs
    /// the NZXT mode the active mode names with or without either widget, or
    /// while the battery's panel shows, which has the power mode's stops. A
    /// device found, rather than the NZXT settings alone, so that a machine
    /// without one doesn't follow the daemon for nothing.
    pub(super) fn follow_power_mode(&self) {
        use crate::widgets::{nzxt, powermode};
        let widgets = [powermode::NAME, nzxt::NAME];
        let wanted = widgets.iter().any(|name| self.wanting(name).is_some());
        powermode::follow(wanted || nzxt::found() || self.battery_followed);
    }

    /// Follows GameMode while its games turn the game mode on, by the first
    /// monitor's settings, as the game mode follows them, while the power
    /// mode's panel shows, whose governor GameMode sets, or while the NZXT
    /// devices run a mode picked by hand or the game mode's hold parts,
    /// each of which ends as GameMode puts the governor back.
    pub(super) fn follow_gamemoded(&self) {
        let games = self.gamemode_settings().is_some_and(|c| c.games);
        let alone = crate::widgets::nzxt::alone().is_some();
        let parting = crate::gamemode::parting();
        crate::gamemoded::follow(games || self.powermode_followed || alone || parting);
    }

    /// The traffic's settings of the first monitor whose bar holds the
    /// traffic widget, or else of the one its open panel is on, or none
    /// where neither is.
    pub(super) fn traffic(&self) -> Option<&config::Net> {
        self.wanting("net").map(|m| &m.config.net)
    }

    /// The monitor whose settings widget `name`'s threads follow: the
    /// first whose bar holds it, as [`Shell::holding`] has it, or else the
    /// one a card shows its panel on, one of [`Screen::unheld`], until that
    /// card has gone: a reader then starts as such a panel opens, and rests
    /// once it has folded, as it draws what the reader gathers until then.
    pub(super) fn wanting(&self, name: &str) -> Option<&Monitor> {
        self.holding(name).or_else(|| {
            let (card, _) = (self.cards_showing()).find(|(card, content)| {
                matches!(content, Content::Widget(n) if *n == name) && !card.gone()
            })?;
            self.monitors.get(&card.spec.parent.0)
        })
    }

    /// Every card with what it shows, those waiting and the active one.
    pub(super) fn cards_showing(&self) -> impl Iterator<Item = (&liquid::Card, Content)> {
        (self.others.iter().map(|o| (&o.card, o.content)))
            .chain(self.popup.iter().map(|p| (p, self.content)))
    }

    /// The widgets no bar holds whose panels show on cards that have yet to
    /// go, as [`Shell::wanting`] counts them.
    fn unheld_shown(&self) -> Vec<&'static str> {
        let mut names: Vec<_> = (self.cards_showing())
            .filter(|(card, _)| !card.gone())
            .filter_map(|(_, content)| match content {
                Content::Widget(name) if self.holding(name).is_none() => Some(name),
                _ => None,
            })
            .collect();
        names.sort_unstable();
        names.dedup();
        names
    }

    /// Asked after every batch of events: the widgets' threads follow the
    /// panels of widgets no bar holds as those open and go, which happens
    /// in more places than one, as a card folds, moves to another widget or
    /// goes with its monitor. GameMode is followed, besides for its games,
    /// while the power mode's panel shows, whether a bar holds the widget
    /// or not, as [`Shell::follow_gamemoded`] has it. The battery's last day
    /// and the power mode are followed while the battery's panel shows,
    /// which alone draws the one and switches the other, whether a bar
    /// holds the widget or not.
    pub(super) fn follow_unheld(&mut self) {
        let shown = self.unheld_shown();
        if shown != self.unheld_followed {
            self.unheld_followed = shown;
            self.follow_widgets();
        }
        use crate::widgets::powermode;
        let shows = self.panel_shows(powermode::NAME);
        if shows != self.powermode_followed {
            self.powermode_followed = shows;
            // GameMode changes the governor only as games start and quit,
            // which a closed panel needn't hear of: it reads it as it opens.
            if shows {
                powermode::reread_governor();
            }
            self.follow_gamemoded();
        }
        let shows = self.panel_shows(crate::widgets::battery::NAME);
        if shows != self.battery_followed {
            self.battery_followed = shows;
            crate::widgets::battery::follow_history(shows);
            self.follow_power_mode();
        }
    }

    /// Whether a card that has yet to go shows widget `name`'s panel, as
    /// [`Shell::wanting`] counts it.
    fn panel_shows(&self, name: &str) -> bool {
        (self.cards_showing()).any(|(card, content)| {
            matches!(content, Content::Widget(n) if n == name) && !card.gone()
        })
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
                    warn!("keeping the settings' changes from before: {e}");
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
    /// changes of the settings' window changed.
    pub(super) fn apply_again(&mut self, file: &Path) -> bool {
        self.apply(self.source.clone(), self.chunk.clone(), file)
    }

    /// The settings `source`, with the window's changes over them, for every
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
        let hangs = self.hangs(None);
        if configs
            .iter()
            .any(|(id, c)| self.monitors[id].config.hud != c.hud)
        {
            self.hud.toggled = None;
        }
        for (id, config) in configs {
            if let Some(m) = self.monitors.get_mut(&id) {
                m.config = config;
                m.screen = Screen::new(&m.config, m.size(), m.own_scale(), &mut self.fonts);
                m.screen
                    .on_monitor(m.output.name.as_deref().unwrap_or_default());
                self.tick = None;
            }
            self.thin(id);
        }
        // `bar.hide` may have changed.
        self.maximised_changed();
        self.follow_widgets();
        self.retune_indicator();
        self.relook_column();
        self.retheme(true);
        self.rehang_cards(hangs);
        // `layout.columns` may have changed, or the widget have moved.
        self.tabs_changed();
        self.fonts.sweep();
        // A change that leaves a surface its size, such as of the radius
        // alone, brings no configure to draw it again.
        self.redraw = Redraw::Everything;
        true
    }

    /// Where the open cards hang, only those on monitor `only` where it is
    /// given, for [`Shell::rehang_cards`] once the panels are made again: by
    /// the panel's place among the panels, which it keeps, while its
    /// surface's place among the surfaces moves with the frame's tiles
    /// before it.
    pub(super) fn hangs(&self, only: Option<OutputId>) -> Hangs {
        let hung = |p: &liquid::Card| {
            let (output, surface) = p.spec.parent;
            let m = self.monitors.get(&output)?;
            Some((output, m.screen.panel_index(m.size(), surface)?))
        };
        let cards = (self.popup.iter()).chain(self.others.iter().map(|o| &o.card));
        Hangs(
            cards
                .filter(|p| only.is_none_or(|o| p.spec.parent.0 == o))
                .map(|p| (p.id(), hung(p)))
                .collect(),
        )
    }

    /// The cards `hangs` names take their monitors' settings in the middle
    /// of their motion, and move with their panels, or go with them. The
    /// others stay as they are.
    pub(super) fn rehang_cards(&mut self, hangs: Hangs) {
        let mut dropped = Vec::new();
        if let Some(mut p) = self.popup.take() {
            match self.rehang(&mut p, self.content, &hangs) {
                true => self.popup = Some(p),
                false => dropped.push((p.id(), self.content, p.spec.parent)),
            }
        }
        let others = std::mem::take(&mut self.others);
        for mut o in others {
            match self.rehang(&mut o.card, o.content, &hangs) {
                true => self.others.push(o),
                false => dropped.push((o.card.id(), o.content, o.card.spec.parent)),
            }
        }
        self.cards_dropped(dropped);
        // Their widgets were made again with the settings, and know nothing
        // of the cards that show their panels.
        for (card, content) in self.cards_showing() {
            let (output, surface) = card.spec.parent;
            if let Content::Widget(name) = content
                && hangs.0.contains_key(&card.id())
                && !card.closing()
                && let Some(w) =
                    (self.monitors.get(&output)).and_then(|m| m.panel_widget(surface, name))
            {
                w.panel_opened();
            }
        }
        // Grown with the settings, a card may now reach over another.
        let ids: Vec<_> = (self.others.iter().map(|o| o.card.id()))
            .chain(self.popup.as_ref().map(liquid::Card::id))
            .filter(|id| hangs.0.contains_key(id))
            .collect();
        for id in ids {
            self.keep_apart(id, false, false);
        }
    }

    /// Sets what the settings' window changed.
    pub(super) fn set(&mut self, change: Vec<(&'static str, changes::Value)>) {
        for (path, value) in change {
            self.changes.set(path, value);
        }
        self.keep();
    }

    /// Writes the `files` the file chooser chose for setting `path`, as its
    /// text field would, or into the list it adds to, where the setting
    /// takes them.
    pub(super) fn write_chosen(&mut self, path: &'static str, files: Vec<String>) {
        // The window's monitor's, whose settings it showed; any other's once
        // the window has closed, which a chooser still open outlives.
        let Some(monitor) = (self.window_monitor()).or_else(|| self.monitors.values().next())
        else {
            return;
        };
        match crate::settings::chosen(path, files, &monitor.config) {
            Ok(change) if change.is_empty() => {}
            Ok(change) => self.set(change),
            Err(why) => crate::chooser::refuse(path, why),
        }
    }

    /// Drops what the settings' window set for `paths`, and inside each,
    /// with one write of the file.
    pub(super) fn unset(&mut self, paths: &[&str]) {
        for path in paths {
            self.changes.unset(path);
        }
        self.keep();
    }

    /// Writes what the settings' window changed beside the settings, and
    /// applies it at once, rather than when the write comes back as a change
    /// of the file. The engine asks for the surfaces again, as after any
    /// change.
    fn keep(&mut self) {
        if let Some(file) = self.changes_file()
            && let Err(e) = self.changes.write(&file)
        {
            warn!(file = %file.display(), "cannot keep the settings' changes: {e}");
        }
        let file = self
            .changes_file()
            .unwrap_or_else(|| PathBuf::from(changes::FILE));
        if self.apply_again(&file) {
            self.reshape = true;
        }
    }

    /// Hangs `p` from the panel it hung from before the panels were made
    /// again, panel `i` of monitor `output` as `hangs` has it, where that
    /// panel is now. Returns `false` where it hangs from no panel now, and
    /// goes. A card `hangs` doesn't name stays as it is. It shows `content`,
    /// which says where it opens from now.
    fn rehang(&self, p: &mut liquid::Card, content: Content, hangs: &Hangs) -> bool {
        let Some(&hung) = hangs.0.get(&p.id()) else {
            return true;
        };
        let hung = hung.and_then(|(output, i)| {
            let m = self.monitors.get(&output)?;
            Some((output, m.screen.panel_surface(m.size(), i)?))
        });
        let Some((output, surface)) = hung else {
            return false;
        };
        let Some(place) = self.place_for(content, output, surface, p.size) else {
            return false;
        };
        let m = &self.monitors[&output];
        (p.anim, p.border) = (m.animation(), m.config.border);
        p.spec.parent = place.spec.parent;
        p.spec.parent_at = place.spec.parent_at;
        // The popup covers the monitor in tonish's pixels, whose number a
        // new scale changes as a new monitor does.
        p.spec.size = place.spec.size;
        p.reframe(place.docks);
        true
    }
}
