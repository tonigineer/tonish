use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use engine::renderer::InlayId;
use engine::{
    App, Button, Cursor, Drawn, Key, On, Output, OutputId, Paint, Painter, PopupSpec, Redraw,
    Reply, Scroll, SurfaceId, SurfaceSpec, WindowSpec,
};
use tracing::{debug, info};

use super::{Content, Extra, Shell, pulse};
use crate::about;
use crate::hud;
use crate::ipc::{self, Message};
use crate::liquid;
use crate::restart::{self, Rebuild};
use crate::theme::schemes;
use crate::widgets::{launcher, notifications, player, power, video};

/// A touchpad's pixels to a notch of the wheel where they zoom a graph:
/// about as far as a flick of two fingers takes.
const ZOOM_PIXELS: f32 = 40.0;

/// `scroll` as the notches that zoom a graph. A touchpad's pixels zoom too,
/// as notches: a zoom has no rows for the fingers to follow.
pub(super) fn zoom_notches(scroll: Scroll) -> f32 {
    match scroll {
        Scroll::Steps(steps) => steps,
        Scroll::Pixels(pixels) => pixels / ZOOM_PIXELS,
    }
}

fn reply(text: impl Into<String>) -> Reply {
    Reply {
        text: text.into(),
        quit: false,
    }
}

impl App for Shell {
    /// Runs the settings for a monitor it doesn't know yet, and again for
    /// one that has changed. For one it knows as it is, `changed` has run
    /// them already.
    fn surfaces(&mut self, out: &Output) -> Vec<SurfaceSpec> {
        match self.monitors.get(&out.id).map(|m| m.output == *out) {
            None => self.add_monitor(out),
            Some(false) => self.change_monitor(out),
            Some(true) => {}
        }
        let monitor = &self.monitors[&out.id];
        let pieces =
            (monitor.screen.pieces(monitor.size()).into_iter()).map(|p| p.surface(monitor.size()));
        let extras = (self.extras(monitor).into_iter()).map(|e| self.extra_spec(monitor, e));
        pieces.chain(extras).collect()
    }

    fn zoom(&self, out: OutputId) -> f32 {
        self.monitors.get(&out).map_or(1.0, |m| m.config.scale)
    }

    fn draw(&mut self, out: OutputId, surface: SurfaceId, paint: &mut Paint) {
        self.draw_surface(out, surface, paint);
    }

    fn watched(&self) -> Vec<PathBuf> {
        self.file
            .iter()
            .cloned()
            .chain(self.changes_file())
            .chain(self.rebuild.as_ref().map(|r| r.program().to_path_buf()))
            .chain(schemes::dconf())
            .chain(schemes::files())
            .collect()
    }

    fn changed(&mut self, path: &Path) -> bool {
        if let Some(r) = self.rebuild.as_mut().filter(|r| r.program() == path) {
            debug!(program = %path.display(), "program changed");
            r.changed(Instant::now());
            return false;
        }
        if schemes::dconf().as_deref() == Some(path) {
            // Asked only while the scheme follows the desktop: asking runs
            // gsettings, and dconf changes with every setting any app keeps
            // there.
            if let Some(was) = self.desktop_light {
                let light = schemes::desktop_light();
                if light != was {
                    debug!(light, "the desktop's preference changed");
                    self.desktop_light = Some(light);
                    self.retheme(true);
                }
            }
            return false;
        }
        if schemes::files().iter().any(|f| f == path) {
            debug!(file = %path.display(), "colour scheme changed");
            schemes::reread();
            self.retheme(true);
            return false;
        }
        self.reload(path)
    }

    /// Asked after every batch of events, it is where a widget's change,
    /// such as the clock's next minute, is drawn.
    fn to_redraw(&mut self) -> Redraw {
        self.step_theme();
        self.step_pulse();
        // A panel may have filled its monitor or gone back to its card at a
        // key, a message or a change of its own, as a video that stops.
        self.follow_cover();
        // Before what the player tells is drawn, which an opening that
        // loads the current video changes.
        self.follow_video_card();
        let icons_shown = [
            launcher::NAME,
            crate::widgets::network::NAME,
            crate::widgets::sound::NAME,
            crate::widgets::workspaces::NAME,
            notifications::NAME,
        ]
        .map(Content::Widget);
        if crate::icons::arrived() {
            if icons_shown.contains(&self.content) {
                self.draw_popup_again();
            }
            // The sound's faces and the workspaces' windows on the bar are
            // apps' icons too, as are the notifications' and their
            // pictures.
            self.redraw_widget(crate::widgets::sound::NAME);
            self.redraw_widget(crate::widgets::workspaces::NAME);
            self.redraw_column();
            // The settings' preview of a notification shows a picture too.
            if self.window.is_some() && self.settings.shows(notifications::NAME) {
                self.redraw_window();
            }
        }
        // Settings closed with the list of fonts open never draw a frame
        // without it, which would let its line's face go, so it goes with
        // their window.
        if self.window.is_none() {
            self.fonts.end_preview();
        } else if self.fonts.arrived() {
            self.redraw_window();
        }
        // Both asked, so that each forgets its arrival: one left standing
        // would draw the window again at the next batch for nothing.
        if crate::wallpaper::arrived() | crate::widgets::nzxt::preview_arrived() {
            self.redraw_window();
        }
        if crate::chooser::changed() {
            if let Some((path, files)) = crate::chooser::chosen() {
                self.write_chosen(path, files);
            }
            // The Choose buttons say "Choosing…" until it is answered.
            self.redraw_window();
        }
        // Before the network's change is asked, which a paste into its
        // fields makes.
        for (to, text) in crate::clipboard::pasted() {
            self.paste(to, &text);
        }
        self.refresh_about();
        self.step_window();
        self.slide_window();
        if crate::widgets::tray::changed() {
            self.redraw_widget(crate::widgets::tray::NAME);
            // A menu the tray's thread read, for the panel.
            if self.content == Content::Widget(crate::widgets::tray::NAME) {
                self.panel_resized();
            }
        }
        for (changed, name) in [
            (
                crate::widgets::network::changed as fn() -> bool,
                crate::widgets::network::NAME,
            ),
            (
                crate::widgets::bluetooth::changed,
                crate::widgets::bluetooth::NAME,
            ),
            (
                crate::widgets::powermode::changed,
                crate::widgets::powermode::NAME,
            ),
            (
                crate::widgets::battery::changed,
                crate::widgets::battery::NAME,
            ),
            (
                crate::widgets::updates::changed,
                crate::widgets::updates::NAME,
            ),
            (power::changed, power::NAME),
            (
                crate::widgets::brightness::changed,
                crate::widgets::brightness::NAME,
            ),
            (
                crate::widgets::stats::disks_changed,
                crate::widgets::stats::DISKS,
            ),
            (crate::widgets::nzxt::changed, crate::widgets::nzxt::NAME),
            (video::changed, video::NAME),
            (player::changed, player::NAME),
        ] {
            if changed() {
                if name == crate::widgets::brightness::NAME {
                    self.brightness_changed();
                }
                // The NZXT devices run the NZXT mode the active mode names,
                // the NZXT panel says which and why, and the settings mark
                // the one that runs.
                if name == crate::widgets::powermode::NAME {
                    crate::widgets::nzxt::mode_changed();
                    if self.content == Content::Widget(crate::widgets::nzxt::NAME) {
                        self.draw_popup_again();
                    }
                    // The battery's panel has the power mode's stops, and a
                    // row for them once the daemon is read.
                    if self.content == Content::Widget(crate::widgets::battery::NAME) {
                        self.panel_resized();
                    }
                }
                // The pending tick was set by how the song before ran, up
                // to a minute ahead where nothing played.
                if name == player::NAME {
                    self.tick = None;
                }
                let nzxt = name == crate::widgets::nzxt::NAME;
                // A device found or gone, with or without the widget, which
                // the power mode's reader follows for the presets, and a
                // mode picked on the panel, which GameMode's signal ends.
                if nzxt {
                    self.follow_power_mode();
                    self.follow_gamemoded();
                }
                // The NZXT part of the settings shows the readings, with the
                // pictures as they are made, and the power mode's panel has a
                // row for it once a Kraken is found.
                if (nzxt || name == crate::widgets::powermode::NAME)
                    && self.settings.shows(crate::widgets::nzxt::NAME)
                {
                    self.redraw_window();
                }
                if nzxt && self.content == Content::Widget(crate::widgets::powermode::NAME) {
                    self.panel_resized();
                }
                self.redraw_widget(name);
                if self.content == Content::Widget(name) {
                    self.panel_resized();
                }
            }
        }
        if crate::hyprland::changed() {
            self.fullscreen_changed();
            self.urgent_changed();
            self.maximised_changed();
            self.layouts_changed();
            self.tabs_changed();
            self.redraw_widget(crate::widgets::layout::NAME);
            self.redraw_widget(crate::widgets::workspaces::NAME);
            if self.content == Content::Widget(crate::widgets::workspaces::NAME) {
                self.panel_resized();
            }
            // Its mark may set out for another workspace.
            self.tick = None;
        }
        if crate::widgets::sound::changed() {
            self.redraw_widget(crate::widgets::sound::NAME);
            if self.content == Content::Widget(crate::widgets::sound::NAME) {
                self.panel_resized();
            }
            self.sound_changed();
        }
        self.step_indicator();
        self.step_hiding();
        if notifications::changed() {
            self.notifications_changed();
            self.redraw_widget(notifications::NAME);
            if self.content == Content::Widget(notifications::NAME) {
                self.panel_resized();
            }
            // The settings' switch for Do not disturb, which the bell's
            // panel and the messages turn too.
            if self.settings.shows(notifications::NAME) {
                self.redraw_window();
            }
            // Do not disturb's end, which the bell wakes for.
            self.tick = None;
        }
        self.step_quiet();
        self.step_column();
        self.step_power();
        self.step_gamemode();
        self.step_light();
        if crate::widgets::updates::to_close()
            && self.content == Content::Widget(crate::widgets::updates::NAME)
        {
            self.close();
        }
        self.step_beside();
        match self.tick {
            None => self.tick(false),
            Some(due) if due <= Instant::now() => self.tick(true),
            Some(_) => {}
        }
        // A loose card the pointer has gone from long enough closes, as a
        // click elsewhere would close it.
        match (self.away, self.close_after()) {
            (Some(since), Some(after)) if since.elapsed() >= after => {
                self.away = None;
                self.close();
            }
            (_, None) => self.away = None,
            _ => {}
        }
        self.step_announcement();
        self.show_hover();
        self.reap();
        self.follow_unheld();
        std::mem::take(&mut self.redraw)
    }

    fn awake(&self) -> bool {
        power::awake::on()
    }

    fn wake(&self) -> Option<Instant> {
        let restart = self.rebuild.as_ref().and_then(Rebuild::due);
        let handing_back = self.handing_back.iter().map(|&(_, until)| until).min();
        // The sound's indicator comes and goes in `to_redraw` and in its
        // drawing, after the engine has asked `to_reshape` for this batch:
        // without a wake, its surface would wait for whatever event came
        // next, half a second later in the headless sway.
        let reshape = self.reshape.then(Instant::now);
        [
            reshape,
            self.tick,
            handing_back,
            self.hover_due(),
            self.announce_due(),
            self.indicator_due(),
            self.hide_due(),
            self.column_due(),
            self.light_due(),
            self.quiet_due(),
            self.power_due(),
            restart,
            self.live_due.filter(|_| self.live()),
            self.slide_due,
            self.window_due(),
            video::let_go_at(),
            self.away
                .zip(self.close_after())
                .map(|(since, after)| since + after),
        ]
        .into_iter()
        .flatten()
        .min()
    }

    /// Any other click on a panel folds the loose card, as a click outside
    /// it would: the compositor ends its grab on its own only for clicks
    /// outside every surface of tonish. A card that stays, pinned or free,
    /// stays for every click but one on its pin, or on the widget it opened
    /// from.
    fn pressed(&mut self, on: On, at: (f32, f32), button: Button) {
        self.pointer_moved(on);
        // The settings' window is beside the cards, as any window: a press
        // on it leaves them as they are.
        if on == On::Window {
            self.window_pressed(at, button);
            return;
        }
        // A card opened from here on takes the grab, as a press lets it.
        self.from_key = false;
        self.end_hold();
        if self.indicator_pressed(on, at, button)
            || self.column_pressed(on, at, button)
            || self.bar_pressed(on, at)
        {
            return;
        }
        // A press on what the pointer rests on is what it came for: its
        // hover would only come in the way, of a panel that closes too,
        // for as long as the pointer stays on it.
        if let Some(r) = &mut self.resting {
            r.shown = true;
        }
        if let On::Surface(output, surface) = on {
            self.pressed_at = Some((output, surface, at));
        }
        // A widget whose parts each do something of their own, as the
        // tray's icons, answers first.
        if let On::Surface(output, surface) = on
            && self.press_bar(output, surface, at, button)
        {
            return;
        }
        match on {
            // The settings, in a window of their own beside the bar. The
            // loose card folds, as at any click on the bar elsewhere.
            On::Surface(output, _) if button == Button::Right => {
                if self.loose() {
                    self.close();
                }
                self.open_window(Some(output));
            }
            // A widget's panel opens from it, and closes at a click on it
            // too, as any other click on the bar closes a card.
            On::Surface(output, surface) => match self.widget_at(output, surface, at) {
                // A widget without a panel is the bar elsewhere to any card
                // but its own hover, which is all it has to show.
                Some((name, ..)) if self.without_panel(output, surface, name) => {
                    if self.loose() && !self.shows(Content::Hover(name)) {
                        self.close();
                    }
                }
                // Its panel, even beside a pinned one of the same widget: it
                // grows out of the bar over the badge, which folds back
                // into the bar under it.
                Some((name, panel, spot)) if self.shows(Content::Hover(name)) => {
                    self.open(name, panel, spot)
                }
                Some((name, _, _)) if self.shows(Content::Widget(name)) => {
                    self.bring(Content::Widget(name));
                    self.close();
                }
                Some((name, panel, spot)) => self.open(name, panel, spot),
                None if self.loose() => self.close(),
                None => {}
            },
            // Hyprland keeps the pointer on the grab's surface while the
            // grab lasts, over the bar too (see `Shell::home`), so that a
            // press on the bar comes as one on the popup, outside its cards,
            // and the grab ends just after it. Sway sends it to the bar
            // itself.
            On::Popup(output) if let Some((surface, local)) = self.bar_under(output, at) => {
                self.passed_on = Some(Instant::now());
                self.pressed(On::Surface(output, surface), local, button);
            }
            On::Popup(output) => {
                self.activate(output, at, true);
                if !self.on_active(on) {
                    // On none of this monitor's cards, the active card on
                    // another monitor: a click elsewhere, which folds a loose
                    // one.
                    if self.loose() {
                        self.close();
                    }
                    return;
                }
                let pinned = self.popup.as_ref().is_some_and(liquid::Card::pinned);
                self.press_card(at, button, pinned);
            }
            On::Window => {}
        }
    }

    fn moved(&mut self, on: On, at: (f32, f32)) {
        self.pointer_moved(on);
        if self.held_moved(on, at) {
            return;
        }
        if on == On::Window {
            // Off the loose card and its bar, as over any other window.
            self.pointer_home(false);
            self.window_moved(at);
            return;
        }
        if self.indicator_moved(on, at) || self.column_moved(on, at) || self.bar_moved(on, at) {
            return;
        }
        self.pointer_home(self.home(on, at));
        self.moved_from_press(on, at);
        if let On::Surface(output, surface) = on {
            self.rest(output, surface, Some(at));
        }
        if let On::Popup(output) = on {
            self.activate(output, at, false);
            // Waiting cards hear of the pointer only here, for their grips
            // and pins to light under it.
            let lit = (self.others.iter_mut())
                .filter(|o| o.card.spec.parent.0 == output)
                .fold(false, |lit, o| o.card.drag(at) | lit);
            if lit {
                self.redraw_also(on);
            }
        }
        if self.on_active(on) && matches!(self.content, Content::Widget(_)) {
            self.panel_pointer = Some(at);
            if self.panel_widget().is_some_and(|w| w.follows_pointer()) {
                self.draw_popup_again();
                // What it shows under the pointer may change by itself once
                // the pointer has moved, as the OS panel's statistics end.
                self.tick = None;
            }
        }
        if self.on_active(on)
            && let Some(p) = &mut self.popup
            && p.drag(at)
        {
            self.draw_popup_again();
        }
    }

    fn scrolled(&mut self, on: On, at: (f32, f32), scroll: Scroll, shift: Option<bool>) {
        if on == On::Window {
            self.window_scrolled(at, scroll, shift);
            return;
        }
        if self.indicator_scrolled(on, at, scroll) || self.column_scrolled(on) || self.bar_away(on)
        {
            return;
        }
        // Hyprland's grab keeps the wheel over the bar on the popup, as it
        // does a press (see `Shell::home`).
        if let On::Popup(output) = on
            && let Some((surface, local)) = self.bar_under(output, at)
        {
            self.scrolled(On::Surface(output, surface), local, scroll, shift);
            return;
        }
        // A wheel over a widget on the bar, such as the sound's volume.
        if let On::Surface(output, surface) = on
            && let Scroll::Steps(steps) = scroll
            && steps != 0.0
            && let Some((name, ..)) = self.widget_at(output, surface, at)
            && let Some(w) = self
                .monitors
                .get(&output)
                .and_then(|m| m.widget(surface, name))
        {
            w.scroll(steps);
        }
        if let On::Popup(output) = on {
            self.activate(output, at, false);
        }
        // Shift and the wheel over a graph on a widget's panel zoom it, and
        // the wheel alone where Shift can't be known, as on a card that
        // doesn't have the keyboard.
        let notches = zoom_notches(scroll);
        if self.on_active(on)
            && matches!(self.content, Content::Widget(_))
            && shift != Some(false)
            && notches != 0.0
            && let Some(rect) = self.popup.as_ref().map(|p| p.rect())
            && (self.panel_widget())
                .is_some_and(|w| w.zoom_panel(renderer::Point::new(at.0, at.1), rect, notches))
        {
            self.draw_popup_again();
            self.tick = None;
            return;
        }
        // A wheel on a widget's panel, such as on one of the sound's volumes.
        if self.on_active(on)
            && matches!(self.content, Content::Widget(_))
            && let Scroll::Steps(steps) = scroll
            && steps != 0.0
            && let Some(rect) = self.popup.as_ref().map(|p| p.rect())
            && (self.panel_widget())
                .is_some_and(|w| w.scroll_panel(renderer::Point::new(at.0, at.1), rect, steps))
        {
            self.draw_popup_again();
            // A scroll may glide, a frame at a time.
            self.tick = None;
        }
    }

    fn left(&mut self, on: On) {
        if on == On::Window {
            self.window_left();
            return;
        }
        if self.indicator_left(on) || self.column_left(on) {
            return;
        }
        self.bar_left(on);
        if let On::Surface(output, surface) = on {
            self.rest(output, surface, None);
        }
        let parent = self.popup.as_ref().map(|p| p.spec.parent);
        let ours = match on {
            On::Surface(output, surface) => parent == Some((output, surface)),
            _ => self.on_active(on),
        };
        if ours {
            self.pointer_home(false);
        }
        if let On::Popup(output) = on {
            let lit = (self.others.iter_mut())
                .filter(|o| o.card.spec.parent.0 == output)
                .fold(false, |lit, o| o.card.leave() | lit);
            if lit {
                self.redraw_also(on);
            }
        }
        if self.on_active(on) && self.panel_pointer.take().is_some() {
            self.draw_popup_again();
            self.tick = None;
        }
        if !self.on_active(on) {
            return;
        }
        let Some(p) = self.popup.as_mut() else {
            return;
        };
        if p.leave() {
            self.draw_popup_again();
        }
    }

    /// A click on the pin of a card docked away from the bar closes it,
    /// which nothing else outside the bar does.
    fn released(&mut self, on: On, at: (f32, f32), button: Button) {
        if button == Button::Left && (self.indicator_released() || self.released_held(on, at)) {
            return;
        }
        if on == On::Window {
            self.window_released(button);
            return;
        }
        if self.on_active(on)
            && button == Button::Left
            && let Some(w) = self.panel_widget()
        {
            w.release_panel();
        }
        if self.on_active(on)
            && button == Button::Left
            && let Some(p) = &mut self.popup
        {
            let unpinned = p.release_button(at);
            let carried = p.held();
            p.release();
            let id = p.id();
            if unpinned {
                self.close();
            } else {
                // Let go over another card, it moves off it, off the edge
                // too where the edge has no room left.
                if carried {
                    self.keep_apart(id, false, true);
                }
                self.draw_popup_again();
            }
        }
    }

    fn cursor(&self, on: On, at: (f32, f32)) -> Cursor {
        if self.holding.is_some() {
            return Cursor::Grabbing;
        }
        if on == On::Window {
            return self.window_cursor(at);
        }
        if self.indicator_pressable(on, at) || self.column_pressable(on, at) {
            return Cursor::Pointer;
        }
        // Over the panel filling the monitor, the card's grip and button
        // hidden under it.
        if let On::Popup(output) = on
            && self.filled(output)
        {
            return Cursor::Default;
        }
        let active =
            (self.popup.as_ref()).filter(|p| self.on_active(on) && (p.held() || p.on_card(at)));
        let Some(p) = active else {
            // Over a waiting card only its grip and pin act, until a press
            // makes it the active card.
            let On::Popup(output) = on else {
                return Cursor::Default;
            };
            return (self.others.iter().rev())
                .find(|o| o.card.spec.parent.0 == output && o.card.on_card(at))
                .map_or(Cursor::Default, |o| o.card.cursor(at));
        };
        let rect = p.rect();
        match p.cursor(at) {
            Cursor::Default
                if self
                    .panel_widget()
                    .is_some_and(|w| w.pressable(renderer::Point::new(at.0, at.1), rect)) =>
            {
                Cursor::Pointer
            }
            cursor => cursor,
        }
    }

    /// The compositor gives the keyboard to the settings' window or to a
    /// popup, and with both open, `on` tells whose a key is: what is typed
    /// into the launcher must not land in a field of the settings.
    fn key(&mut self, on: On, key: Key) {
        if on == On::Window {
            self.window_key(key);
            return;
        }
        if key == Key::Escape && self.fullscreen_widget().is_some() {
            self.leave_fullscreen();
            return;
        }
        if self.content == Content::Widget(launcher::NAME)
            && self.popup.as_ref().is_some_and(|p| !p.closing())
            && let Some(typed) = launcher::key(key)
        {
            match typed {
                launcher::Typed::Text | launcher::Typed::Moved => self.launcher_changed(),
                launcher::Typed::Launched => self.close(),
                launcher::Typed::Shell(act) => self.shell_act(act),
                launcher::Typed::Nothing => {}
            }
            return;
        }
        if self.content == Content::Widget(crate::widgets::network::NAME)
            && crate::widgets::network::key(key)
        {
            return;
        }
        // While the update runs, its terminal takes the keys, but Escape.
        if self.content == Content::Widget(crate::widgets::updates::NAME)
            && crate::widgets::updates::key(key)
        {
            return;
        }
        if self.content == Content::Widget(video::NAME) && video::key(key) {
            return;
        }
        self.power_key();
        if self.content == Content::Widget(power::NAME)
            && let Some(settings) = self.power_settings()
            && let Some(typed) = power::key(key, settings)
        {
            match typed {
                power::Typed::Redraw => self.draw_popup_again(),
                power::Typed::Ran => self.close(),
            }
            return;
        }
        if key == Key::Escape {
            self.close();
        }
    }

    fn popups(&self) -> Vec<PopupSpec> {
        self.specs()
    }

    fn popup_dismissed(&mut self) {
        // The end of the grab a press passed on to the bar ended, which
        // has done what it came for already.
        let passed_on = self.passed_on.take();
        if passed_on.is_some_and(|t| t.elapsed() < std::time::Duration::from_millis(500)) {
            return;
        }
        // The pointer went outside every surface of tonish to click, though
        // no motion away from the press may have reached the bar first.
        self.pressed_at = None;
        if self.loose() {
            self.close();
        }
    }

    fn popup_closed(&mut self, output: OutputId) {
        self.drop_cards(output);
    }

    fn window(&self) -> Option<WindowSpec> {
        self.window_spec()
    }

    fn window_closed(&mut self) {
        self.close_window();
    }

    fn window_entered(&mut self, output: OutputId) {
        self.window_on(output);
    }

    /// The file chooser, which opens only from the settings, stacks its
    /// dialog above them.
    fn window_exported(&mut self, handle: Option<&str>) {
        crate::chooser::parent(handle);
    }

    fn output_removed(&mut self, output: OutputId) {
        self.remove_monitor(output);
    }

    /// The figures are drawn again and again for as long as they show, at
    /// their own few frames a second.
    ///
    /// Every surface while one scheme crosses over into another. One the
    /// compositor shows nowhere gets no frames, and takes the last colours
    /// at its next draw. Every surface with a line while the line's pulse is
    /// lit.
    fn animating(&self, on: On) -> bool {
        self.theme_from.is_some() || self.pulse_moves(on) || self.light_moves(on) || self.moving(on)
    }

    fn max_fps(&self, on: On) -> Option<f32> {
        let fps = self.own_fps(on);
        if self.theme_from.is_some() || self.moving(on) {
            return fps;
        }
        // The pulse and the lights are drawn no faster than their own
        // frames, where they are all that moves.
        let least = |fps: Option<f32>, own: f32| Some(fps.map_or(own, |fps| fps.min(own)));
        if self.pulse_moves(on) {
            return least(fps, pulse::FPS);
        }
        match self.light_fps(on).filter(|_| self.light_moves(on)) {
            Some(own) => least(fps, own),
            None => fps,
        }
    }

    fn to_reshape(&mut self) -> bool {
        std::mem::take(&mut self.reshape)
    }

    fn to_quit(&mut self) -> bool {
        if self.quit {
            return true;
        }
        if let Some(r) = &mut self.rebuild
            && r.ready(Instant::now(), crate::widgets::updates::running())
        {
            info!(program = %r.program().display(), "restarting into the new build");
            restart::request();
            return true;
        }
        false
    }

    /// The figures' own frames aren't counted, or they would count
    /// themselves.
    /// The card's surface has shown the bar, so the bar's own surface lets
    /// it, and once that surface shows the bar again, a folded card goes.
    fn drew(&mut self, on: On, drawn: Drawn) {
        if self.extra(on) != Some(Extra::Hud) {
            self.hud.drew(on, drawn, Instant::now());
        }
        match on {
            On::Popup(output) => {
                self.light_drew(output);
                let bars: Vec<_> = (self.cards_on(output))
                    .filter(|p| p.bar().is_some() && !p.gone())
                    .map(|p| p.spec.parent)
                    .filter(|bar| !self.carrying.contains(bar))
                    .collect();
                for bar in bars {
                    self.carrying.push(bar);
                    self.redraw_also(On::Surface(bar.0, bar.1));
                }
            }
            On::Surface(output, surface) => {
                let before = self.handing_back.len();
                self.handing_back
                    .retain(|(bar, _)| *bar != (output, surface));
                if self.handing_back.len() < before {
                    self.reap();
                }
                self.column_drew(output, surface);
            }
            On::Window => {}
        }
    }

    fn gpu_started(&mut self, device: &str) {
        self.hud.gpu_started(device);
    }

    /// The power menu takes the grab opened from a key too, naming the
    /// keyboard's entry into it, so that a click outside closes it however
    /// it opened. Any other card opened from a key goes without, so that the
    /// launcher and the command line stay until Escape or a choice.
    fn popup_grab(&self) -> bool {
        !self.from_key || self.content == Content::Widget(power::NAME)
    }

    fn draw_always(&self) -> Option<bool> {
        Some(about::draw_always())
    }

    fn cpu_only(&self) -> Option<bool> {
        Some(about::cpu_only())
    }

    fn gpu_stopped(&mut self) {
        self.hud.gpu_stopped();
    }

    fn draw_popup(&mut self, output: OutputId, paint: &mut Paint) {
        self.draw_cards(output, paint);
    }

    /// The video's card is the only one that cuts out an inlay.
    fn painter(&mut self, id: InlayId) -> Option<Arc<dyn Painter>> {
        video::painter(id)
    }

    fn inlay_failed(&mut self, id: InlayId) {
        video::sound_only(id);
    }

    fn draw_window(&mut self, paint: &mut Paint) {
        self.draw_settings(paint);
    }

    fn socket(&self) -> Option<PathBuf> {
        ipc::socket_from_env()
    }

    fn message(&mut self, text: &str) -> Reply {
        match Message::parse(text) {
            Some(Message::Quit) => Reply {
                text: "ok".into(),
                quit: true,
            },
            Some(Message::Redraw) => {
                self.redraw = Redraw::Everything;
                reply("ok")
            }
            Some(Message::Clock { action }) => reply(self.widget_message("clock", action)),
            Some(Message::Net { action }) => reply(self.widget_message("net", action)),
            Some(Message::System { action }) => reply(self.widget_message("system", action)),
            Some(Message::Gpu { action }) => reply(self.widget_message("gpu", action)),
            Some(Message::Disks { action }) => {
                reply(self.widget_message(crate::widgets::stats::DISKS, action))
            }
            Some(Message::Os { action }) => reply(self.widget_message("os", action)),
            Some(Message::Sound { action }) => reply(self.widget_message("sound", action)),
            Some(Message::Hud) => {
                let show = self.toggle_hud();
                reply(if show { "shown" } else { "hidden" })
            }
            Some(Message::Bar { action }) => reply(self.bar_message(action)),
            Some(Message::Launcher { action }) => {
                // No press opens it, and typing into it needs the keyboard.
                self.from_key = true;
                reply(self.widget_message(launcher::NAME, action))
            }
            Some(Message::Vim) => reply(self.vim()),
            Some(Message::Notifications { action }) => reply(self.notifications_message(action)),
            Some(Message::Layout) => reply(self.layout_message()),
            Some(Message::Profile { name }) => reply(self.profile_message(&name.join(" "))),
            Some(Message::Power { action }) => reply(self.power_message(action)),
            Some(Message::Brightness { action }) => reply(self.brightness_message(action)),
            Some(Message::Battery { action }) => {
                reply(self.widget_message(crate::widgets::battery::NAME, action))
            }
            Some(Message::Bluetooth { action }) => {
                reply(self.widget_message(crate::widgets::bluetooth::NAME, action))
            }
            Some(Message::Updates { action }) => {
                reply(self.widget_message(crate::widgets::updates::NAME, action))
            }
            Some(Message::Powermode { action }) => reply(self.powermode_message(action)),
            Some(Message::Nzxt { action }) => reply(self.nzxt_message(action)),
            Some(Message::Awake { action }) => reply(super::power::awake_message(action)),
            Some(Message::Gamemode { action }) => reply(self.gamemode_message(action)),
            Some(Message::Video { action, what }) => {
                reply(self.video_message(action, &what.join(" ")))
            }
            Some(Message::Player { action }) => reply(self.player_message(action)),
            Some(Message::Settings { action }) => reply(self.settings_message(action)),
            Some(Message::Colours { action }) => reply(super::colours::colours_message(action)),
            None => reply(format!("error: unknown message {text:?}")),
        }
    }
}

impl Shell {
    /// Whether anything of its own moves on `on`, besides what moves every
    /// surface: a change of scheme, the border's pulse and its lights.
    fn moving(&self, on: On) -> bool {
        match on {
            On::Popup(output) => {
                self.cards_on(output).any(liquid::Card::moving)
                    || self.carried_moving(output)
                    || (self.on_active(on) && self.power_moving())
                    || (self.on_active(on) && self.panel_widget().is_some_and(|w| w.panel_moving()))
                    || self.indicator_moving_beside(output)
            }
            On::Window => self.window_moving(),
            On::Surface(output, surface) => match self.extra(on) {
                Some(Extra::Hud) => true,
                Some(Extra::Tab) => self.tab_moving(output),
                Some(Extra::Indicator) => self.indicator_moving(),
                Some(Extra::Notifications) => self.column_moving(),
                Some(Extra::Edge) => false,
                None => self.widgets_moving(output, surface) || self.hide_moving(output, surface),
            },
        }
    }

    /// The most frames a second `on` is drawn at for what moves on it
    /// besides the border's pulse and its lights.
    fn own_fps(&self, on: On) -> Option<f32> {
        match on {
            On::Popup(output) => {
                let fps = self.monitors.get(&output)?.animation().max_fps;
                (fps > 0.0).then_some(fps)
            }
            On::Window => self.window_fps(),
            on if self.extra(on) == Some(Extra::Hud) => Some(hud::FPS),
            On::Surface(output, _) if self.extra(on) == Some(Extra::Notifications) => {
                let fps = (self.monitors.get(&output))
                    .map(|m| m.animation().max_fps)
                    .filter(|fps| *fps > 0.0);
                self.column_fps(fps)
            }
            // The frame limit holds for the bars too, drawing always as well.
            On::Surface(output, _) => (self.monitors.get(&output))
                .map(|m| m.animation().max_fps)
                .filter(|fps| *fps > 0.0),
        }
    }
}
