use std::path::{Path, PathBuf};
use std::time::Instant;

use engine::{
    App, Button, Cursor, Drawn, Key, On, Output, OutputId, Paint, PopupSpec, Redraw, Reply, Scroll,
    SurfaceId, SurfaceSpec,
};
use tracing::{debug, info};

use super::{Content, DEMO_FPS, Shell};
use crate::about;
use crate::hud::{self, Hud};
use crate::ipc::{self, Message};
use crate::liquid;
use crate::restart::{self, Rebuild};
use crate::settings;
use crate::theme::schemes;
use crate::widgets::launcher;

fn reply(text: impl Into<String>) -> Reply {
    Reply {
        text: text.into(),
        quit: false,
    }
}

impl App for Shell {
    /// Runs the settings for a monitor it doesn't know yet. For one it
    /// knows, `changed` has run them already.
    fn surfaces(&mut self, out: &Output) -> Vec<SurfaceSpec> {
        let known = self.monitors.get(&out.id).is_some_and(|m| m.output == *out);
        if !known {
            self.add_monitor(out);
        }
        let monitor = &self.monitors[&out.id];
        let mut surfaces: Vec<_> = (monitor.screen.pieces(monitor.size()).iter())
            .map(|p| p.surface(monitor.size()))
            .collect();
        if self.hud_shown(monitor) {
            surfaces.push(Hud::surface());
        }
        surfaces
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
        if crate::icons::arrived() && self.content == Content::Widget(launcher::NAME) {
            self.draw_popup_again();
        }
        self.refresh_about();
        match self.tick {
            None => self.tick(false),
            Some(due) if due <= Instant::now() => self.tick(true),
            Some(_) => {}
        }
        self.show_hover();
        let gone = self.popup.as_ref().is_some_and(liquid::Card::gone);
        match self.handing_back {
            Some(until) if gone && until <= Instant::now() => {
                self.handing_back = None;
                self.popup = None;
            }
            Some(_) if !gone => self.handing_back = None,
            _ => {}
        }
        // A bar whose card went another way, as with the monitor or the
        // settings, draws itself again.
        if let Some((output, surface)) = self.carrying
            && !self.carried(output, surface)
        {
            self.carrying = None;
            self.redraw_also(On::Surface(output, surface));
        }
        std::mem::take(&mut self.redraw)
    }

    fn wake(&self) -> Option<Instant> {
        let restart = self.rebuild.as_ref().and_then(Rebuild::due);
        let fading = (self.theme_from.as_ref()).map(|_| Instant::now() + super::FRAME);
        [
            self.tick,
            self.handing_back,
            self.hover_due(),
            restart,
            fading,
            self.live_due.filter(|_| self.live()),
        ]
        .into_iter()
        .flatten()
        .min()
    }

    /// Any other click on a panel closes the settings, as a click outside
    /// them would: the compositor ends their grab on its own only for clicks
    /// outside every surface of tonish. Pinned, they stay for every click
    /// but one on their pin, a right-click on the bar too, which would hang
    /// new ones in their place.
    fn pressed(&mut self, on: On, at: (f32, f32), button: Button) {
        // A card opened from here on takes the grab, as a press lets it.
        self.from_key = false;
        self.pointer_moved(on);
        // A press on what the pointer rests on is what it came for: its
        // hover would only come in the way, of a panel that closes too.
        if let Some(r) = &mut self.resting {
            r.shown = true;
        }
        let pinned = self.popup.as_ref().is_some_and(liquid::Card::pinned);
        match on {
            On::Surface(..) if pinned || self.kept() => {}
            On::Surface(output, surface) if button == Button::Right => {
                // In place of the card open now even where they cannot hang,
                // unlike a widget's panel.
                let size = self.settings_size(output);
                self.popup = self.hang(output, surface, at, size);
                self.unfilled = None;
                self.content = Content::Settings;
                // A panel every time, however they were left.
                self.settings.as_panel();
            }
            On::Surface(output, surface)
                if button == Button::Left && self.switch_at(output, surface, at).is_some() =>
            {
                self.switch(output, surface, at);
            }
            // A widget's panel opens from it, and closes at a click on it
            // too, as any other click on the bar closes a card.
            On::Surface(output, surface) => match self.widget_at(output, surface, at) {
                Some((name, panel, spot)) if self.shows(Content::Hover(name)) => {
                    self.grow(name, panel, spot)
                }
                Some((name, panel, spot)) if !self.shows(Content::Widget(name)) => {
                    self.open(name, panel, spot)
                }
                _ => self.close(),
            },
            On::Popup => self.press_card(at, button, pinned),
        }
    }

    fn moved(&mut self, on: On, at: (f32, f32)) {
        self.pointer_moved(on);
        if let On::Surface(output, surface) = on {
            self.rest(output, surface, Some(at));
        }
        if on == On::Popup && matches!(self.content, Content::Widget(_)) {
            self.panel_pointer = Some(at);
            if self.panel_widget().is_some_and(|w| w.follows_pointer()) {
                self.draw_popup_again();
            }
        }
        if on == On::Popup
            && self.content == Content::Settings
            && let Some(p) = &self.popup
        {
            let rect = p.rect();
            let dragged = self.settings.drag(at, rect);
            if self.settings.hover(Some(at), rect, &self.changes) || dragged {
                self.draw_popup_again();
            }
        }
        if on == On::Popup
            && let Some(p) = &mut self.popup
            && p.drag(at)
        {
            self.draw_popup_again();
        }
    }

    /// Over the settings, the wheel scrolls their page.
    fn scrolled(&mut self, on: On, at: (f32, f32), scroll: Scroll) {
        if on == On::Popup
            && self.content == Content::Settings
            && let Some(p) = &self.popup
            && self.settings.scroll(at, p.rect(), scroll, &self.changes)
        {
            self.draw_popup_again();
        }
    }

    fn left(&mut self, on: On) {
        if let On::Surface(output, surface) = on {
            self.rest(output, surface, None);
        }
        if on == On::Popup && self.panel_pointer.take().is_some() {
            self.draw_popup_again();
        }
        let Some(p) = self.popup.as_mut().filter(|_| on == On::Popup) else {
            return;
        };
        let grip = p.leave();
        let rect = p.rect();
        if self.settings.hover(None, rect, &self.changes) || grip {
            self.draw_popup_again();
        }
    }

    /// A click on the pin of a card docked away from the bar closes it,
    /// which nothing else outside the bar does.
    fn released(&mut self, on: On, at: (f32, f32), button: Button) {
        if on == On::Popup
            && button == Button::Left
            && let Some(p) = &mut self.popup
        {
            let unpinned = p.release_pin(at);
            p.release();
            let parent = p.spec.parent.0;
            if unpinned {
                self.close();
            } else {
                self.draw_popup_again();
            }
            let config = self.monitors.get(&parent).map(|m| &m.config);
            if let Some(config) = config
                && let settings::Response::Change(change) = self.settings.release(config)
            {
                self.set(change);
            }
        }
    }

    fn cursor(&self, on: On, at: (f32, f32)) -> Cursor {
        let Some(p) = self.popup.as_ref().filter(|_| on == On::Popup) else {
            return Cursor::Default;
        };
        let rect = p.rect();
        match p.cursor(at) {
            Cursor::Default
                if self.content == Content::Settings
                    && self.settings.pressable(at, rect, &self.changes) =>
            {
                Cursor::Pointer
            }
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

    /// A text field on the settings, while one is typed into, takes every
    /// key, Escape too, which then leaves the field rather than the panel.
    fn key(&mut self, key: Key) {
        if self.content == Content::Widget(launcher::NAME)
            && self.popup.as_ref().is_some_and(|p| !p.closing())
            && let Some(typed) = launcher::key(key)
        {
            match typed {
                launcher::Typed::Text => self.launcher_changed(true),
                launcher::Typed::Moved => self.launcher_changed(false),
                launcher::Typed::Launched => self.close(),
                launcher::Typed::Shell(act) => self.shell_act(act),
                launcher::Typed::Nothing => {}
            }
            return;
        }
        if self.content == Content::Settings
            && let Some(response) = self.settings.key(key)
        {
            self.respond(response);
            return;
        }
        if key == Key::Escape {
            self.close();
        }
    }

    /// Filling a monitor, the settings hold no grab, which would keep
    /// every click for them, but take the keyboard as a window does.
    fn popup(&self) -> Option<PopupSpec> {
        let kept = self.kept();
        self.popup.as_ref().map(|p| {
            let mut spec = p.spec.clone();
            if kept {
                spec.grab = false;
                spec.on_demand = true;
            }
            spec
        })
    }

    fn popup_dismissed(&mut self) {
        if !self.kept() {
            self.close();
        }
    }

    fn popup_closed(&mut self) {
        self.popup = None;
    }

    /// The figures are drawn again and again for as long as they show, at
    /// their own few frames a second.
    fn animating(&self, on: On) -> bool {
        match on {
            On::Popup => {
                self.popup.as_ref().is_some_and(liquid::Card::moving)
                    || self.demo()
                    || (self.content == Content::Settings && self.settings.moving())
            }
            On::Surface(output, _) => {
                self.is_hud(on) || (launcher::moving() && launcher::output() == Some(output))
            }
        }
    }

    fn max_fps(&self, on: On) -> Option<f32> {
        match on {
            On::Popup => {
                let p = self.popup.as_ref()?;
                let fps = self
                    .monitors
                    .get(&p.spec.parent.0)?
                    .config
                    .animation
                    .max_fps;
                let fps = (fps > 0.0).then_some(fps);
                // A setting's animation alone looks no smoother at more, and
                // a surface the monitor's size at a fast monitor's rate costs
                // the GPU.
                if self.demo() && !p.moving() {
                    return Some(fps.map_or(DEMO_FPS, |f| f.min(DEMO_FPS)));
                }
                fps
            }
            on if self.is_hud(on) => Some(hud::FPS),
            // The frame limit holds for the bars too, drawing always as well.
            On::Surface(output, _) => (self.monitors.get(&output))
                .map(|m| m.config.animation.max_fps)
                .filter(|fps| *fps > 0.0),
        }
    }

    fn to_reshape(&mut self) -> bool {
        std::mem::take(&mut self.reshape)
    }

    fn to_quit(&mut self) -> bool {
        if let Some(r) = &mut self.rebuild
            && r.ready(Instant::now())
        {
            info!(program = %r.program().display(), "restarting into the new build");
            restart::request();
            return true;
        }
        self.quit
    }

    /// The figures' own frames aren't counted, or they would count
    /// themselves.
    /// The card's surface has shown the bar, so the bar's own surface lets
    /// it, and once that surface shows the bar again, a folded card goes.
    fn drew(&mut self, on: On, drawn: Drawn) {
        if !self.is_hud(on) {
            self.hud.drew(on, drawn, Instant::now());
        }
        let Some(p) = &self.popup else {
            return;
        };
        let parent = p.spec.parent;
        match on {
            On::Popup if p.bar().is_some() && !p.gone() && self.carrying != Some(parent) => {
                if let Some((output, surface)) = self.carrying.replace(parent) {
                    self.redraw_also(On::Surface(output, surface));
                }
                self.redraw_also(On::Surface(parent.0, parent.1));
            }
            On::Surface(output, surface)
                if self.handing_back.is_some() && p.gone() && parent == (output, surface) =>
            {
                self.handing_back = None;
                self.popup = None;
            }
            _ => {}
        }
    }

    fn gpu_started(&mut self, device: &str) {
        self.hud.gpu_started(device);
    }

    fn popup_grab(&self) -> bool {
        !self.from_key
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

    fn draw_popup(&mut self, paint: &mut Paint) {
        self.draw_card(paint);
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
            Some(Message::Hud) => {
                let show = self.toggle_hud();
                reply(if show { "shown" } else { "hidden" })
            }
            Some(Message::Launcher { action }) => {
                // No press opens it, for a grab to name, and typing into it
                // needs the keyboard.
                self.from_key = true;
                reply(self.widget_message(launcher::NAME, action))
            }
            Some(Message::Vim) => reply(self.vim()),
            None => reply(format!("error: unknown message {text:?}")),
        }
    }
}
