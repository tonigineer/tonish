//! The settings' window: when it opens and closes, what it draws, and the
//! events on it, which all go to [`Settings`](crate::settings::Settings)
//! with the window as the box they are laid out in. The compositor places
//! and sizes it as any window, so nothing here knows where it is, only how
//! large it was last drawn and which monitor it is on.

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};
use std::time::{Duration, Instant};

use engine::{Button, Cursor, Key, On, OutputId, Paint, Redraw, Scroll, WindowMode, WindowSpec};
use jiff::Zoned;
use renderer::{Point, Rect};
use tracing::{debug, info, warn};

use super::app::zoom_notches;
use super::{DEMO_FPS, Monitor, Shell};
use crate::config::SettingsWindow;
use crate::icons::symbols::Symbols;
use crate::ipc::{Message, SettingsAction};
use crate::widgets::Pen;
use crate::widgets::graph::SLIDE_EVERY;
use crate::widgets::notifications;
use crate::{hyprland, settings, wallpaper};

/// The window's class behind the engine's prefix, `tonish-settings`, which
/// a compositor's window rules name, such as one that floats it.
const NAME: &str = "settings";
const TITLE: &str = "tonish settings";
/// How large it opens where the compositor leaves that to it, as for a
/// floating window, with room for the sidebar beside one column of groups,
/// and the least it lays out for, one column with its controls. In tonish's
/// pixels.
const SIZE: (u32, u32) = (980, 700);
const LEAST: (u32, u32) = (420, 360);
/// The special workspace the settings open on in Hyprland while they fill
/// the monitor, over the workspace shown, so that nothing tiles round them.
/// Maximized, they open on the workspace shown, beside the bar they change.
const SPECIAL: &str = "tonish";
/// How long the settings wait for Hyprland to show their special
/// workspace, after which they open where Hyprland puts them, so that a
/// Hyprland that never answers costs half a second.
const WAIT: Duration = Duration::from_millis(500);

/// The settings' window while it is open.
pub(super) struct Window {
    /// The monitor it is on, whose settings it shows, since they may differ
    /// by monitor: where it was asked for until the engine says where the
    /// compositor put it.
    output: Option<OutputId>,
    /// How large it was last drawn, in tonish's pixels, which a press
    /// lands on.
    size: (f32, f32),
    shown: Shown,
}

/// Whether the window is to be made yet.
enum Shown {
    /// Hyprland was asked at the instant held to show the settings' special
    /// workspace: a window maps onto the special workspace shown on the
    /// focused monitor (`Window.cpp` in Hyprland 0.57.2), so it is made
    /// only once that shows. The answer arrives in the atomic, from the
    /// thread that asked, or at once where the workspace shows already.
    Waiting(Instant, Arc<AtomicU8>),
    Ready,
}

/// Hyprland's answer, in [`Shown::Waiting`]'s atomic.
const UNANSWERED: u8 = 0;
const SHOWN: u8 = 1;
const REFUSED: u8 = 2;

impl Shown {
    /// None while the window waits, and once it may be made, why it is
    /// made without its special workspace, where it is.
    fn ready(&self, now: Instant) -> Option<Option<&'static str>> {
        match self {
            Shown::Ready => Some(None),
            Shown::Waiting(since, answer) => match answer.load(Ordering::Relaxed) {
                SHOWN => Some(None),
                REFUSED => Some(Some("refused")),
                _ if now >= *since + WAIT => Some(Some("no answer")),
                _ => None,
            },
        }
    }
}

/// The monitor a window on `output` shows the settings of, or the first
/// where that one is gone or unknown. A function of the monitors alone, so
/// that drawing can borrow the fonts and the settings beside them.
pub(super) fn monitor_of(
    monitors: &HashMap<OutputId, Monitor>,
    output: Option<OutputId>,
) -> Option<&Monitor> {
    (output.and_then(|o| monitors.get(&o)))
        .or_else(|| monitors.iter().min_by_key(|(id, _)| id.0).map(|(_, m)| m))
}

impl Shell {
    pub(super) fn window_spec(&self) -> Option<WindowSpec> {
        self.window.as_ref()?.shown.ready(Instant::now())?;
        Some(WindowSpec {
            name: NAME,
            title: TITLE.into(),
            size: SIZE,
            least: LEAST,
            mode: match self.window_mode() {
                SettingsWindow::Maximized => WindowMode::Maximized,
                SettingsWindow::Fullscreen => WindowMode::Fullscreen,
                SettingsWindow::Normal => WindowMode::Normal,
            },
        })
    }

    /// How the settings' window asks to be shown, as the settings of the
    /// monitor it is on say.
    fn window_mode(&self) -> SettingsWindow {
        self.window_monitor()
            .map_or(SettingsWindow::Maximized, |m| m.config.settings.window)
    }

    /// The monitor whose settings the window shows.
    pub(super) fn window_monitor(&self) -> Option<&Monitor> {
        monitor_of(&self.monitors, self.window.as_ref()?.output)
    }

    /// The monitor the window is on, for a message that follows the
    /// pointer onto it.
    pub(super) fn window_output(&self) -> Option<OutputId> {
        self.window_monitor().map(|m| m.output.id)
    }

    /// How long until Do not disturb's end while the window shows its
    /// switch, which turns off then.
    pub(super) fn switch_ends_in(&self, now: &Zoned) -> Option<Duration> {
        if self.window.is_none() || !self.settings.shows(notifications::NAME) {
            return None;
        }
        notifications::dnd_ends_in(now)
    }

    /// The window as the box the settings are laid out in.
    fn window_rect(&self) -> Option<[Point; 2]> {
        let (w, h) = self.window.as_ref()?.size;
        Some([Point::new(0.0, 0.0), Point::new(w, h)])
    }

    /// Opens the settings, on monitor `output` as far as tonish can tell
    /// before the compositor places them. Filling the monitor in Hyprland,
    /// they open once their special workspace shows. Open already, Hyprland
    /// shows them, their special workspace where it is hidden; elsewhere
    /// they stay as they are: only the compositor can bring a window to
    /// the front.
    pub(super) fn open_window(&mut self, output: Option<OutputId>) {
        if self.window.is_some() {
            if let Some(c) = hyprland::own_window() {
                hyprland::show_window(&c);
            }
            return;
        }
        info!("settings opened");
        self.window = Some(Window {
            output,
            size: (SIZE.0 as f32, SIZE.1 as f32),
            shown: Shown::Ready,
        });
        if self.window_mode() != SettingsWindow::Fullscreen || !hyprland::present() {
            return;
        }
        let answer = Arc::new(AtomicU8::new(UNANSWERED));
        let told = Arc::clone(&answer);
        hyprland::show_special(SPECIAL, move |shown| {
            told.store(if shown { SHOWN } else { REFUSED }, Ordering::Relaxed);
            engine::nudge();
        });
        debug!(workspace = %SPECIAL, "settings wait for their special workspace");
        if let Some(w) = &mut self.window {
            w.shown = Shown::Waiting(Instant::now(), answer);
        }
    }

    /// Ends the wait for the special workspace once [`Shown::ready`] says
    /// the window may be made, and logs why where the settings open without
    /// it. [`Shell::window_spec`] asks `ready` itself, so the window doesn't
    /// wait for this. Sets the family the list of fonts' keys put off once
    /// they rest, even where the window closed before they did.
    pub(super) fn step_window(&mut self) {
        if let Some(change) = self.settings.font_rested(Instant::now()) {
            self.respond(change);
        }
        let Some(w) = &mut self.window else {
            return;
        };
        let Some(ready) = w.shown.ready(Instant::now()) else {
            return;
        };
        if let (Shown::Waiting(..), Some(why)) = (&w.shown, ready) {
            debug!(reason = %why, "settings open without their special workspace");
        }
        w.shown = Shown::Ready;
    }

    /// When the settings stop waiting for their special workspace without
    /// an answer, or set the family the list of fonts' keys put off.
    pub(super) fn window_due(&self) -> Option<Instant> {
        let waiting = self.window.as_ref().and_then(|w| match &w.shown {
            Shown::Waiting(since, _) => Some(*since + WAIT),
            Shown::Ready => None,
        });
        waiting.into_iter().chain(self.settings.font_due()).min()
    }

    /// Opens the settings on monitor `output` at widget `name`'s part, or
    /// shows that part in them where they are open.
    pub(super) fn open_window_at(&mut self, output: Option<OutputId>, name: &str) {
        self.open_window(output);
        if let Some(w) = &self.window {
            self.settings.show_widget(name, w.size);
        }
        self.redraw_window();
    }

    /// Closes the settings, with what is open in them.
    pub(super) fn close_window(&mut self) {
        if self.window.take().is_none() {
            return;
        }
        info!("settings closed");
        self.settings.cancel();
        wallpaper::forget();
    }

    /// The answer to a message to the settings.
    pub(super) fn settings_message(&mut self, action: SettingsAction) -> String {
        let open = self.window.is_some();
        match action {
            SettingsAction::Show => return if open { "open" } else { "closed" }.into(),
            SettingsAction::Open => self.open_window(self.focused_monitor()),
            SettingsAction::Close => self.close_window(),
            SettingsAction::Toggle if open => {
                self.close_window();
                return "closed".into();
            }
            SettingsAction::Toggle => {
                self.open_window(self.focused_monitor());
                return "opened".into();
            }
        }
        "ok".into()
    }

    /// Why the command line can't close the settings now, by the message's
    /// line, which crosses out its row and `q`'s: none while they are open.
    pub(super) fn window_barred(&self) -> Option<(String, String)> {
        let close = Message::Settings {
            action: SettingsAction::Close,
        };
        (self.window.is_none()).then(|| (close.line(), "The settings window isn't open".into()))
    }

    /// The compositor put the window on monitor `output`, whose settings
    /// it shows from now.
    pub(super) fn window_on(&mut self, output: OutputId) {
        if let Some(w) = &mut self.window
            && w.output != Some(output)
        {
            w.output = Some(output);
            self.redraw_also(On::Window);
        }
    }

    pub(super) fn redraw_window(&mut self) {
        if self.window.is_some() {
            self.redraw_also(On::Window);
        }
    }

    /// The settings over the whole window, at full strength: a window has
    /// no opening of tonish's own to fade through.
    pub(super) fn draw_settings(&mut self, paint: &mut Paint) {
        let Some(w) = &mut self.window else {
            return;
        };
        w.size = paint.size;
        let Some(m) = monitor_of(&self.monitors, w.output) else {
            return;
        };
        let screen = m.size();
        let pixels = |v: f32| (v * paint.scale).round() as usize;
        wallpaper::aim(wallpaper::Wanted {
            monitor: m.output.name.clone(),
            screen,
            pixels: (pixels(screen.0), pixels(screen.1)),
            set: wallpaper::set_path(&m.config.theme.wallpaper),
        });
        self.fonts.choose(&m.config.font);
        let now = Zoned::now();
        let mut pen = Pen {
            fonts: &mut self.fonts,
            theme: &self.theme,
            scale: paint.scale,
            now: &now,
            controls: m.config.controls,
            icons: Symbols::from_config(&m.config),
            shadow: m.config.shadow,
            place: None,
            pulse: 0.0,
        };
        let rect = [Point::new(0.0, 0.0), Point::new(w.size.0, w.size.1)];
        paint.scene.push(Rect {
            p0: rect[0],
            p1: rect[1],
            color: self.theme.surface,
        });
        self.settings.draw(
            paint.scene,
            rect,
            1.0,
            &m.config,
            screen,
            &self.changes,
            &mut pen,
            paint.time,
        );
        // Do not disturb's switch, whose end the tick leaves out where it
        // was worked out before the switch came into sight, as when the
        // window opens on it: every way it comes into sight draws it. A tick
        // still to be worked out is left to `Shell::tick`, which counts the
        // switch: set here, it would put off the widgets' next changes,
        // which only that finds, until the switch's end. Read after the
        // draw, which may take a while, so as to wake at the end rather than
        // that long after it.
        if let Some(d) = self.switch_ends_in(&Zoned::now()) {
            let due = Instant::now() + d;
            if self.tick.is_some_and(|t| due < t) {
                self.tick = Some(due);
            }
        }
    }

    pub(super) fn window_pressed(&mut self, at: (f32, f32), button: Button) {
        let Some(rect) = self.window_rect() else {
            return;
        };
        let output = self.window.as_ref().and_then(|w| w.output);
        let Some(m) = monitor_of(&self.monitors, output) else {
            return;
        };
        let response = match button {
            Button::Left => (self.settings).press(at, rect, &m.config, m.size(), &self.changes),
            Button::Right => self.settings.press_right(at, rect, &self.changes),
            _ => return,
        };
        self.respond(response);
    }

    pub(super) fn window_moved(&mut self, at: (f32, f32)) {
        let Some(rect) = self.window_rect() else {
            return;
        };
        let dragged = self.settings.drag(at, rect);
        if self.settings.hover(Some(at), rect, &self.changes) || dragged {
            self.redraw_also(On::Window);
        }
    }

    pub(super) fn window_left(&mut self) {
        let Some(rect) = self.window_rect() else {
            return;
        };
        if self.settings.hover(None, rect, &self.changes) {
            self.redraw_also(On::Window);
        }
    }

    pub(super) fn window_released(&mut self, button: Button) {
        if button != Button::Left {
            return;
        }
        let output = self.window.as_ref().and_then(|w| w.output);
        let Some(m) = monitor_of(&self.monitors, output) else {
            return;
        };
        let response = self.settings.release(&m.config);
        self.respond(response);
    }

    /// Shift and the wheel over a graph of the About area zoom it, and the
    /// wheel alone where Shift can't be known, as on a widget's panel; any
    /// other wheel scrolls.
    pub(super) fn window_scrolled(&mut self, at: (f32, f32), scroll: Scroll, shift: Option<bool>) {
        let Some(rect) = self.window_rect() else {
            return;
        };
        let notches = zoom_notches(scroll);
        let zoomed = shift != Some(false)
            && notches != 0.0
            && self.settings.zoom(at, rect, notches, &self.changes);
        if zoomed || self.settings.scroll(at, rect, scroll, &self.changes) {
            self.redraw_also(On::Window);
        }
    }

    pub(super) fn window_cursor(&self, at: (f32, f32)) -> Cursor {
        match self.window_rect() {
            Some(rect) => self.settings.cursor(at, rect, &self.changes),
            None => Cursor::Default,
        }
    }

    /// A key typed on the window goes to what is open in the settings: the
    /// field typed into; the list of fonts, through which Up, Down, Page Up,
    /// Page Down, Home and End move, setting the family they move to, and
    /// which Enter closes; or with Escape a list or a sheet, which it
    /// closes; with no field typed into, `:` opens the command line, whose
    /// `:q` closes the window. With nothing open, Escape closes the
    /// settings while `settings.window` has them fill the monitor, as an
    /// overlay closes. Maximized or as a normal window, it does nothing: the
    /// window is no dialog, and closes as the compositor's other windows do,
    /// or at its ✕.
    pub(super) fn window_key(&mut self, key: Key) {
        match self.settings.key(key) {
            Some(response) => self.respond(response),
            None if key == Key::Escape && self.window_mode() == SettingsWindow::Fullscreen => {
                self.close_window()
            }
            None => {}
        }
    }

    /// The window again once the About area's graphs have slid on, as
    /// often as a panel's graph slides, while one of them follows now. On a
    /// timer rather than at the compositor's frames: the window may be as
    /// large as the monitor, and a graph glides at ten draws a second.
    pub(super) fn slide_window(&mut self) {
        if self.window.is_none() || !self.settings.sliding() {
            self.slide_due = None;
            return;
        }
        let now = Instant::now();
        // A draw for another reason, as at each of tonish's figures, slides
        // them too, and the next is due a slide after it, rather than just
        // after it as well.
        let drawing = match &self.redraw {
            Redraw::Everything => true,
            Redraw::Surfaces(ons) => ons.contains(&On::Window),
            Redraw::Nothing => false,
        };
        if !drawing && self.slide_due.is_some_and(|due| due > now) {
            return;
        }
        self.slide_due = Some(now + SLIDE_EVERY);
        self.redraw_window();
    }

    /// Whether the settings move by themselves: a part that eases to where
    /// it was scrolled, a setting's animation, or a graph that zooms.
    pub(super) fn window_moving(&self) -> bool {
        self.window.is_some() && (self.settings.moving() || self.settings.animating())
    }

    /// The most frames a second the window draws while it moves.
    pub(super) fn window_fps(&self) -> Option<f32> {
        let fps = (self.window_monitor())
            .map(|m| m.animation().max_fps)
            .filter(|fps| *fps > 0.0);
        // A setting's animation alone looks no smoother at more, and a
        // window may be as large as the monitor, which at a fast monitor's
        // rate costs the GPU. A graph's zoom is held to it for that cost.
        if self.settings.animating() && !self.settings.moving() {
            return Some(fps.map_or(DEMO_FPS, |f| f.min(DEMO_FPS)));
        }
        fps
    }

    /// What the settings ask for, at a press or a key.
    pub(super) fn respond(&mut self, response: settings::Response) {
        match response {
            settings::Response::Nothing => {}
            settings::Response::Redraw => self.redraw_window(),
            settings::Response::Close => self.close_window(),
            settings::Response::CommandLine => {
                if let Some(why) = self.vim().strip_prefix("error:") {
                    warn!("command line could not open:{why}");
                }
            }
            settings::Response::Change(change) => {
                // The drawing's switches, the game mode and Do not
                // disturb hold while tonish runs, as the command line's and
                // the messages' do, and go to no file.
                let (session, change): (Vec<_>, Vec<_>) = change
                    .into_iter()
                    .partition(|(p, _)| p.starts_with("session."));
                for (path, value) in session {
                    let on = value == crate::changes::Value::Bool(true);
                    match path {
                        "session.draw_always" => crate::about::set_draw_always(on),
                        "session.cpu_only" => crate::about::set_cpu_only(on),
                        "session.gamemode" => {
                            self.turn_gamemode(on, crate::gamemode::By::User);
                        }
                        "session.dnd" => {
                            self.notifications_message(if on {
                                crate::ipc::NotificationAction::DndOn
                            } else {
                                crate::ipc::NotificationAction::DndOff
                            });
                        }
                        _ => {}
                    }
                    self.redraw_window();
                }
                if !change.is_empty() {
                    self.set(change);
                }
                // A change that comes to what the settings were already
                // draws nothing by itself, but may add or drop a row's arrow.
                self.redraw_window();
            }
            settings::Response::Unset(paths) => {
                self.unset(&paths);
                self.redraw_window();
            }
            settings::Response::Profile(act) => self.profile_act(act),
        }
    }
}
