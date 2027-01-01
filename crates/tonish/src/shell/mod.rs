//! What tonish shows on every monitor. The engine's questions all arrive
//! in `app.rs`, which hands each one to the file of the shell it is about.

mod app;
mod bar;
mod brightness;
mod cards;
mod colours;
mod draw;
mod gamemode;
mod hide;
mod hold;
mod hover;
mod indicator;
mod layout;
mod light;
mod notifications;
mod nzxt;
mod paste;
mod place;
mod player;
mod power;
mod powermode;
mod profile;
mod pulse;
mod reload;
mod screen;
#[cfg(test)]
mod tests;
mod video;
mod window;

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use engine::renderer::Point;
use engine::{On, Output, OutputId, Redraw, SurfaceId};
use tracing::{info, warn};

use crate::changes::{self, Changes};
use crate::config::{self, Animation, Config, Rule};
use crate::fonts::Fonts;
use crate::hud::Hud;
use crate::liquid;
use crate::panel::{Component, Panel};
use crate::profiles::Profiles;
use crate::restart::Rebuild;
use crate::settings;
use crate::theme::{Theme, apps, overrides, schemes};
use crate::widgets::layout::tab::Tab;
use crate::widgets::notifications::column::Column;
use crate::widgets::sound::indicator::{Levels, Showing};
use crate::widgets::{Launcher, Widget};
use hover::{Announced, Resting};
use indicator::EdgeRest;
pub use screen::{Piece, Screen};

/// tonish as the engine's [`App`](engine::App): every monitor's settings and
/// screen, the cards on its popup, the settings' window, and the surfaces of
/// its own beside the bars.
pub struct Shell {
    /// The colours drawn with now, which cross over to `theme_to` from
    /// `theme_from` as a scheme or the mode changes.
    pub theme: Theme,
    theme_to: Theme,
    theme_from: Option<(Theme, Instant)>,
    /// The pulse of the border's line, while something lit it.
    pulse: pulse::Pulse,
    /// How many windows asked for attention at Hyprland's last change, which
    /// one more is told from.
    urgent: usize,
    /// The lights round the border's line, on each monitor whose settings
    /// run any.
    lights: HashMap<OutputId, light::Light>,
    /// The surfaces a light was over when the lights were last stepped.
    light_over: Vec<On>,
    /// The monitors whose popup has shown a frame with their lights, and
    /// draws them all while it has cards.
    light_popups: Vec<OutputId>,
    /// When the lights are next stepped, while any run.
    light_due: Option<Instant>,
    /// The desktop's light or dark preference, read the first time a mode
    /// of Auto needs it, and again whenever dconf's database changes.
    desktop_light: Option<bool>,
    /// When tonish's own figures are next taken, while the settings' About
    /// area or the OS widget's panel reads them: on a timer of its own
    /// rather than by drawing what shows them that often, which would hold
    /// back every other frame of it.
    live_due: Option<Instant>,
    /// When the settings' window is next drawn for its graphs to slide,
    /// while the About area shows one that follows now.
    slide_due: Option<Instant>,
    /// The card open now was opened by a key, as `tonish msg vim` does: it
    /// has the keyboard without the grab, until a press, and stays until
    /// Escape or a choice. The power menu takes the grab all the same
    /// ([`App::popup_grab`](engine::App::popup_grab)).
    from_key: bool,
    /// The command line carries out what was typed on it, so a panel that
    /// opens meanwhile opens from the line rather than from a press or a
    /// key binding.
    from_line: bool,
    /// The card open now was opened from the command line: it hangs in the
    /// monitor's top left corner whatever `panel.opens` says
    /// ([`Shell::opens_at`]), since no pointer is at its widget and the
    /// eyes are on the line.
    by_line: bool,
    /// The card open now is the panel of a widget its monitor's bar doesn't
    /// hold, which opens where `panel.unheld` says ([`Shell::opens_at`]).
    unheld: bool,
    /// The command line ran `quit`, which [`App::to_quit`] answers, as the
    /// engine ends at a quit message's reply.
    ///
    /// [`App::to_quit`]: engine::App::to_quit
    quit: bool,
    /// When a press on the popup went to the bar under it, whose grab the
    /// compositor ends just after: that end folds nothing the press opened.
    passed_on: Option<Instant>,
    /// The settings script, which runs again for every monitor.
    source: String,
    /// The chunk name the script's errors start with.
    chunk: String,
    file: Option<PathBuf>,
    /// Every monitor the engine has asked about.
    monitors: HashMap<OutputId, Monitor>,
    redraw: Redraw,
    /// The active card, from when it opens until it has folded back, which
    /// events on cards and keys go to, as `cards.rs` has it.
    popup: Option<liquid::Card>,
    /// What the active card shows.
    content: Content,
    /// What the active card showed before it went to another widget's
    /// place, and that card's id, until it has faded out, as
    /// [`Shell::move_to`] has it.
    leaving: Option<(Content, u64)>,
    /// The cards waiting beside it: pinned, free, or folding away.
    others: Vec<cards::Open>,
    /// Cards to fold once the cards docked to them have folded.
    fold_after: Vec<u64>,
    /// What the settings show and how far each part is scrolled, kept
    /// between openings.
    settings: settings::Settings,
    /// The settings' window, while they are open.
    window: Option<window::Window>,
    /// What the settings changed, over the settings file: the active
    /// profile's changes.
    changes: Changes,
    /// The profiles beside the settings file; none with the built-in
    /// settings, which have no file.
    profiles: Option<Profiles>,
    hud: Hud,
    fonts: Fonts,
    /// When a widget next shows something else, which the engine wakes
    /// the shell at. `None` until worked out, and where nothing changes.
    tick: Option<Instant>,
    /// The monitor the pointer was last on, where a widget's panel opens
    /// for a message.
    pointer_on: Option<OutputId>,
    /// The surfaces changed other than through the settings, as when the
    /// figures were hidden, and the engine has yet to ask for them.
    reshape: bool,
    /// The widget the pointer rests on, on the bar, which shows its hover
    /// once it has rested there for its monitor's `hover.delay`.
    resting: Option<Resting>,
    /// The hover brought out without the pointer, to say that what its
    /// widget shows changed, from when it comes out until it has gone.
    announced: Option<Announced>,
    /// The layout of the workspace in view on each monitor at Hyprland's
    /// last reading, by its connector's name, which a change of one is told
    /// from: Hyprland posts no event for it.
    layouts: HashMap<String, String>,
    /// The layout widget's tab on each monitor, from when columns go out of
    /// view there until it has gone back into the bar.
    tabs: HashMap<OutputId, Tab>,
    /// The bar's hiding on each monitor, from when it is first asked to
    /// hide until it is shown and still again.
    hiding: HashMap<OutputId, hide::Hiding>,
    /// The output's and the input's volumes as last seen, which tell a
    /// change of either apart.
    levels: Levels,
    /// Each monitor's brightness as last seen, by the monitor's name, as a
    /// share of its most, where tonish can set it: the brightness reader
    /// says only that something changed, not what.
    brightness_levels: HashMap<String, f32>,
    /// The sound's indicator, from when a change or the right edge brings
    /// it out until it has gone back in.
    indicator: Option<Showing>,
    /// The right edge the pointer rests on, which brings the indicator out.
    edge: Option<EdgeRest>,
    /// The monitor the power menu is out on, folding or not, whose
    /// indicator hangs from the menu's side, on the popup, rather than from
    /// the monitor's edge on a surface of its own. It changes only with
    /// `reshape`, as the extras do, which leave that surface out meanwhile.
    power_out: Option<OutputId>,
    /// The monitor whose popup draws the indicator beside the power menu
    /// with the menu's side out past the monitor's edge, which leaves the
    /// indicator's own surface out. Until the side is past it, as the menu
    /// starts to grow and once it has folded back in, both draw the
    /// indicator in the same place, so that neither hands over a frame
    /// that shows none. It changes only with `reshape`, as the extras do.
    indicator_carried: Option<OutputId>,
    /// Since when the open power menu has been idle, without a key and with
    /// the pointer off it, or none while the pointer is on it.
    power_idle: Option<Instant>,
    /// The notifications' column, from when the first comes out until the
    /// last has gone back into the bar.
    column: Option<Column>,
    /// `notifications.low` of the first monitor, as
    /// [`Shell::follow_readers`] last read it, by which low notifications
    /// are refused while no monitor is left: once the monitors have all
    /// gone, the last one's.
    last_low: Rule,
    /// When quiet hours next start or end, which the shell wakes for to
    /// turn Do not disturb, set again as the settings change and as each
    /// passes.
    quiet_due: Option<Instant>,
    /// When a notification's sound last started, which keeps a burst of
    /// them to one sound.
    last_sound: Option<Instant>,
    /// The monitors Hyprland last said show a fullscreen window, which
    /// list no edge, and show a change as `sound.fullscreen` says.
    fullscreen: Vec<OutputId>,
    /// Those of them where the window is an app's rather than tonish's own
    /// settings, which hold notifications back as `notifications.dnd` says:
    /// the settings' own Send a Test is to show over them.
    app_fullscreen: Vec<OutputId>,
    /// Where the last press on a bar was, on which monitor and surface,
    /// until the pointer moves from it. Hyprland takes the pointer off the
    /// bar as each grab starts and gives it back as the grab ends, though
    /// it hasn't moved, so that coming back onto a widget there is no
    /// reason to show its hover.
    pressed_at: Option<(OutputId, SurfaceId, (f32, f32))>,
    /// Where the pointer is on a widget's panel, while it is.
    panel_pointer: Option<(f32, f32)>,
    /// Since when the pointer has been gone from the loose card and the
    /// bar it hangs from, which the card closes after a while.
    away: Option<std::time::Instant>,
    /// The program tonish runs from, watched for a new build, where `main`
    /// asks for that.
    rebuild: Option<Rebuild>,
    /// The bars whose surfaces draw nothing, because the popup on their
    /// monitor, which has shown a frame since a card opened from them, draws
    /// them with their cards.
    carrying: Vec<(OutputId, SurfaceId)>,
    /// The bars, and until when, that the last card hanging from each, folded
    /// back, waits for to show the bar again on their own surfaces before it
    /// goes, so that nothing shows no bar in between. The wait ends at once
    /// when that surface has drawn, and then at the latest, for one that
    /// never draws.
    handing_back: Vec<((OutputId, SurfaceId), Instant)>,
    /// The bar whose surface draws nothing because the notifications'
    /// column, which has shown a frame as its island, draws it in its place.
    column_carrying: Option<(OutputId, SurfaceId)>,
    /// The bar, and until when, that the column, back in it, waits for to
    /// show itself again before it goes, as `handing_back` has it for a
    /// card.
    column_handing_back: Option<((OutputId, SurfaceId), Instant)>,
    /// The press a widget holds on to, until the button goes up.
    holding: Option<hold::Holding>,
    /// The widgets no bar holds whose panels their threads were last told
    /// to follow, by [`Shell::follow_unheld`].
    unheld_followed: Vec<&'static str>,
    /// Whether the power mode's panel showed when GameMode was last told,
    /// by [`Shell::follow_unheld`].
    powermode_followed: bool,
    /// Whether the battery's panel showed when its last day and the power
    /// mode were last followed, by [`Shell::follow_unheld`].
    battery_followed: bool,
}

/// The longest a folded card waits for its bar's surface.
const HANDING_BACK: Duration = Duration::from_millis(250);

/// The most frames a second for a setting's animation or a graph's zoom on
/// the settings, whose window may be large, while nothing else on them
/// moves.
const DEMO_FPS: f32 = 60.0;

/// A monitor's own scale, exactly, from its mode: `Output::scale` rounds a
/// fractional one up.
pub fn own_scale(o: &Output) -> f32 {
    (o.mode)
        .filter(|_| o.size.0 > 0.0)
        .map_or(o.scale as f32, |((w, _), _)| w as f32 / o.size.0)
}

/// What the settings made of a monitor, kept to tell a save that changes
/// something from one that does not.
pub struct Monitor {
    pub output: Output,
    pub config: Config,
    pub screen: Screen,
}

impl Monitor {
    /// In tonish's pixels, which the settings' scale sets, and which the
    /// surfaces and the card are laid out in.
    pub fn size(&self) -> (f32, f32) {
        config::scaled(self.output.size, self.config.scale)
    }

    /// The motion its cards, its notifications' column, its layout's tab
    /// and its sound's indicator play, and the frames it draws them at: its
    /// own springs, as the game mode plays them by the first monitor's
    /// settings (`gamemode::animation`). The settings' window shows and sets
    /// `config.animation` itself, the user's own springs.
    pub fn animation(&self) -> Animation {
        crate::gamemode::animation(self.config.animation)
    }

    pub fn panel(&self, surface: SurfaceId) -> Option<&Panel> {
        self.screen.panel(self.size(), surface)
    }

    pub fn own_scale(&self) -> f32 {
        own_scale(&self.output)
    }

    /// Where `panel`'s surface lands, as the compositor places it.
    pub fn landing(&self, panel: &Panel) -> engine::Landing {
        let spec = panel.surface(self.size());
        engine::lands(&spec, self.output.size, self.config.scale)
    }

    /// Where the box of the surface `spec` asks for lies on the monitor,
    /// for what it draws across the monitor, as the line's gradient.
    pub fn place(&self, spec: &engine::SurfaceSpec) -> crate::hang::Place {
        let zoom = self.config.scale;
        let l = engine::lands(spec, self.output.size, zoom);
        let app = |at: i32, band: i32| (at + band) as f32 / zoom;
        crate::hang::Place {
            origin: Point::new(app(l.at.0, l.band.0), app(l.at.1, l.band.1)),
            screen: self.size(),
        }
    }

    /// Where `panel`'s box shows on the monitor, by its top-left and
    /// bottom-right corners, in tonish's pixels: what the popup draws
    /// against it, or of it, meets what its own surface draws to the
    /// physical pixel. [`Panel::rect`] has it on a whole pixel of tonish's,
    /// which at a zoom lands up to half a logical pixel off, and the
    /// compositor places a surface, and the engine its box inside it, each
    /// on a whole physical pixel: at a scale of 1.25, a box at 10 logical
    /// pixels, behind a band of 9, starts on the 12th rather than at 12.5,
    /// and a badge hung from 12.5 would leave a sliver of the bar's line
    /// above it.
    pub fn shows(&self, panel: &Panel) -> [Point; 2] {
        let l = self.landing(panel);
        let (scale, zoom) = (self.own_scale(), self.config.scale);
        let start = |at: i32, band: i32| {
            ((at as f32 * scale).round() + (band as f32 * scale).round()) / (scale * zoom)
        };
        let (x, y) = (start(l.at.0, l.band.0), start(l.at.1, l.band.1));
        let (w, h) = (l.size.0 as f32 / zoom, l.size.1 as f32 / zoom);
        [Point::new(x, y), Point::new(x + w, y + h)]
    }

    /// The widget named `name` on the panel that is surface `surface`.
    pub fn widget(&self, surface: SurfaceId, name: &str) -> Option<&dyn Widget> {
        (self.panel(surface)?.components.iter())
            .filter_map(Component::widget)
            .find(|w| w.name() == name)
    }

    /// The widget named `name` whose panel a card hanging from the panel
    /// that is surface `surface` shows: the one on that panel, or one of
    /// [`Screen::unheld`], which a message opens from the bar all the same.
    pub fn panel_widget(&self, surface: SurfaceId, name: &str) -> Option<&dyn Widget> {
        self.widget(surface, name).or_else(|| {
            (self.screen.unheld.iter())
                .filter_map(Component::widget)
                .find(|w| w.name() == name)
        })
    }

    /// The launcher whose card hangs from the panel that is surface
    /// `surface`, on that panel or unheld, as [`Monitor::panel_widget`] has
    /// it.
    pub fn launcher(&self, surface: SurfaceId) -> Option<&Launcher> {
        let held = self.panel(surface).map(|p| &p.components);
        (held.into_iter().flatten())
            .chain(&self.screen.unheld)
            .find_map(|c| match c {
                Component::Launcher(l) => Some(l),
                _ => None,
            })
    }
}

/// Where a widget is on the bar: the monitor, the panel's surface, and the
/// widget's middle on that surface.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Spot {
    output: OutputId,
    surface: SurfaceId,
    middle: (f32, f32),
}

/// A surface of the shell's own, after a monitor's pieces, rather than one
/// the settings lay out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Extra {
    /// The figures in the corner.
    Hud,
    /// The strip along the monitor's right edge that brings the sound's
    /// indicator out.
    Edge,
    /// The layout widget's tab, while it shows under the bar.
    Tab,
    /// The sound's indicator, while it shows on the monitor.
    Indicator,
    /// The notifications' column, while it shows on the monitor.
    Notifications,
}

/// What the open card shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Content {
    /// A widget's panel, by the widget's name.
    Widget(&'static str),
    /// What a widget shows while the pointer rests on it, on a card that
    /// takes no pointer, which a click on the widget grows into its panel.
    Hover(&'static str),
}

impl Default for Shell {
    fn default() -> Self {
        Self::new(config::DEFAULT.into())
    }
}

impl Shell {
    /// `source` is a settings script.
    pub fn new(source: String) -> Self {
        Self {
            theme: Theme::builtin(),
            theme_to: Theme::builtin(),
            theme_from: None,
            pulse: pulse::Pulse::default(),
            urgent: 0,
            lights: HashMap::new(),
            light_over: Vec::new(),
            light_popups: Vec::new(),
            light_due: None,
            desktop_light: None,
            live_due: None,
            slide_due: None,
            from_key: false,
            from_line: false,
            by_line: false,
            unheld: false,
            quit: false,
            passed_on: None,
            source,
            chunk: "=config.luau".into(),
            file: None,
            monitors: HashMap::new(),
            redraw: Redraw::Nothing,
            popup: None,
            // No widget's, until the first card opens.
            content: Content::Widget(""),
            leaving: None,
            others: Vec::new(),
            fold_after: Vec::new(),
            settings: settings::Settings::default(),
            window: None,
            changes: Changes::default(),
            profiles: None,
            hud: Hud::default(),
            fonts: Fonts::default(),
            tick: None,
            pointer_on: None,
            reshape: false,
            resting: None,
            announced: None,
            layouts: HashMap::new(),
            tabs: HashMap::new(),
            hiding: HashMap::new(),
            levels: Levels::default(),
            brightness_levels: HashMap::new(),
            indicator: None,
            edge: None,
            power_out: None,
            indicator_carried: None,
            power_idle: None,
            column: None,
            last_low: Rule::default(),
            quiet_due: None,
            last_sound: None,
            fullscreen: Vec::new(),
            app_fullscreen: Vec::new(),
            pressed_at: None,
            panel_pointer: None,
            away: None,
            rebuild: None,
            carrying: Vec::new(),
            column_carrying: None,
            column_handing_back: None,
            handing_back: Vec::new(),
            holding: None,
            unheld_followed: Vec::new(),
            powermode_followed: false,
            battery_followed: false,
        }
    }

    /// Watches the file it was read from, so that every edit applies without
    /// a restart. Only the built-in settings, which have no file, go
    /// unwatched.
    pub fn read(path: PathBuf) -> Result<Self, String> {
        let source = config::read(&path)?;
        info!(file = %path.display(), "settings read");
        crate::xdg::settings_read_from(&path);
        // Before the changes are read, which a switch cut short may yet
        // bring in.
        let profiles = Profiles::open(&path);
        info!(profile = %profiles.active(), "profile active");
        // The changes are the settings window's own file: one broken by hand
        // is left out, and the settings come up without it rather than not
        // at all.
        let changes = Changes::read(&path.with_file_name(changes::FILE)).unwrap_or_else(|e| {
            warn!("leaving out the settings' changes: {e}");
            Changes::default()
        });
        let mut shell = Self {
            chunk: config::chunk(&path),
            file: Some(path),
            changes,
            profiles: Some(profiles),
            ..Self::new(source)
        };
        shell.profiles_changed();
        Ok(shell)
    }

    /// Restarts into a new build of `program`, the one tonish runs from,
    /// once it is installed over it.
    pub fn restart_on_rebuild(&mut self, program: PathBuf) {
        self.rebuild = Some(Rebuild::new(program));
    }

    pub fn monitor(&self, id: OutputId) -> Option<&Monitor> {
        self.monitors.get(&id)
    }

    /// The monitor whose connector is named `name`, as the compositor's
    /// own messages name it.
    fn named(&self, name: &str) -> Option<OutputId> {
        (self.monitors.iter())
            .find(|(_, m)| m.output.name.as_deref() == Some(name))
            .map(|(id, _)| *id)
    }

    /// Whether the OS widget's panel shows. It names the GPU from the
    /// figures the settings' About area shows, where nothing else names it,
    /// and has no timer of its own for its uptime and its memory, which the
    /// figures' turn draws again.
    fn os_panel(&self) -> bool {
        self.content == Content::Widget(crate::widgets::os::NAME)
            && self.popup.as_ref().is_some_and(|p| !p.closing())
    }

    /// Whether tonish's own figures are read: for the settings' About area,
    /// where they change as they are drawn, or for the OS widget's panel.
    fn live(&self) -> bool {
        (self.window.is_some() && self.settings.live()) || self.os_panel()
    }

    /// tonish's own figures again, and what shows them drawn with them,
    /// when they are due.
    fn refresh_about(&mut self) {
        if !self.live() {
            self.live_due = None;
            return;
        }
        let now = Instant::now();
        if self.live_due.is_some_and(|due| due > now) {
            return;
        }
        self.live_due = Some(now + crate::about::EVERY);
        let mut figures = self.hud.figures(now);
        let mut ids: Vec<_> = self.monitors.keys().copied().collect();
        ids.sort_by_key(|id| id.0);
        figures.monitors = (ids.iter().map(|id| &self.monitors[id]))
            .map(|m| {
                let o = &m.output;
                let (w, h) = o.size;
                format!("{} {w}×{h} at {}", crate::hud::name(o), o.scale)
            })
            .collect();
        crate::about::set_figures(figures);
        if self.os_panel() {
            self.draw_popup_again();
        }
        if self.settings.live() {
            self.redraw_window();
        }
    }

    /// The surfaces of the shell's own on `monitor`, in the order they come
    /// after its pieces. What they are changes only together with
    /// `reshape`, so that the engine's surfaces and this list agree on which
    /// is which until it asks for them again.
    fn extras(&self, monitor: &Monitor) -> Vec<Extra> {
        let mut extras = Vec::new();
        if self.hud_shown(monitor) {
            extras.push(Extra::Hud);
        }
        if self.edge_listed(monitor) {
            extras.push(Extra::Edge);
        }
        // Before the indicator and the column, which come and go far more
        // often: the engine matches surfaces by their place in this list,
        // and makes again one whose place changes.
        if self.tab_listed(monitor.output.id) {
            extras.push(Extra::Tab);
        }
        let id = monitor.output.id;
        if (self.indicator.as_ref()).is_some_and(|s| s.output == id)
            && self.indicator_carried != Some(id)
        {
            extras.push(Extra::Indicator);
        }
        if self.column_hang(monitor.output.id).is_some() {
            extras.push(Extra::Notifications);
        }
        extras
    }

    /// Which of the shell's own surfaces `on` is, if it is one.
    fn extra(&self, on: On) -> Option<Extra> {
        let On::Surface(out, SurfaceId(si)) = on else {
            return None;
        };
        let m = self.monitors.get(&out)?;
        let pieces = m.screen.pieces(m.size()).len();
        self.extras(m).get(si.checked_sub(pieces)?).copied()
    }

    fn hud_shown(&self, monitor: &Monitor) -> bool {
        self.hud.toggled.unwrap_or(monitor.config.hud.show)
    }

    /// The popup's next frame, after which [`App::animating`] keeps the
    /// frames coming for as long as it moves.
    ///
    /// [`App::animating`]: engine::App::animating
    fn draw_popup_again(&mut self) {
        if let Some(p) = &self.popup {
            self.redraw_also(On::Popup(p.spec.parent.0));
        }
    }

    /// The cards that have folded back go, but the last that hangs from a
    /// bar its popup draws waits until the bar's own surface shows the bar
    /// again, or [`HANDING_BACK`] at the latest.
    fn reap(&mut self) {
        self.fold_waiting();
        let now = Instant::now();
        let expired: Vec<_> = (self.handing_back.iter())
            .filter(|(_, until)| *until <= now)
            .map(|(bar, _)| *bar)
            .collect();
        self.handing_back.retain(|(_, until)| *until > now);
        let all = || (self.others.iter().map(|o| &o.card)).chain(&self.popup);
        let gone: Vec<_> = (all().filter(|p| p.gone()))
            .map(|p| {
                let bar = p.spec.parent;
                let hung = all().any(|q| q.spec.parent == bar && !q.gone() && q.bar().is_some());
                (bar, hung)
            })
            .collect();
        let mut keep = Vec::new();
        for (bar, hung) in gone {
            if hung || expired.contains(&bar) {
                continue;
            }
            if let Some(i) = self.carrying.iter().position(|&c| c == bar) {
                self.carrying.remove(i);
                self.handing_back.push((bar, now + HANDING_BACK));
                self.redraw_also(On::Surface(bar.0, bar.1));
            }
            if self.handing_back.iter().any(|(b, _)| *b == bar) {
                keep.push(bar);
            }
        }
        // A bar whose cards went another way, as with the monitor or the
        // settings, draws itself again.
        let lost: Vec<_> = (self.carrying.iter().copied())
            .filter(|&(o, s)| !self.carried(o, s))
            .collect();
        for bar in lost {
            self.carrying.retain(|&c| c != bar);
            self.redraw_also(On::Surface(bar.0, bar.1));
        }
        let gone = |p: &liquid::Card| p.gone() && !keep.contains(&p.spec.parent);
        let dropped = (self.cards_showing())
            .filter(|(p, _)| gone(p))
            .map(|(p, content)| (p.id(), content, p.spec.parent))
            .collect();
        self.others.retain(|o| !gone(&o.card));
        if self.popup.as_ref().is_some_and(gone) {
            self.popup = None;
        }
        self.handing_back.retain(|(bar, _)| keep.contains(bar));
        self.cards_dropped(dropped);
    }

    /// The theme the settings ask for, from the first monitor's, the
    /// scheme with the overrides over it: crossing over to it with `fade`,
    /// or at once, as before the first frame. The other apps take its
    /// colours from the same settings, overrides and all, and some of them
    /// the font's family.
    fn retheme(&mut self, fade: bool) {
        let mut ids: Vec<_> = self.monitors.keys().copied().collect();
        ids.sort_by_key(|id| id.0);
        let Some(m) = ids.first().map(|id| &self.monitors[id]) else {
            return;
        };
        let setting = m.config.theme.clone();
        let family = m.config.font.family.clone();
        let light = match setting.mode {
            config::Mode::Auto => *(self.desktop_light).get_or_insert_with(schemes::desktop_light),
            mode => {
                // Forgotten, so that it is asked again once the scheme
                // follows the desktop again, which may have changed since.
                self.desktop_light = None;
                mode == config::Mode::Light
            }
        };
        let scheme = overrides::apply(schemes::named(&setting.scheme), &setting.overrides);
        // Before the shell's own theme, which leaves out the font and most of
        // the colours the other apps take, and so may stay as it was where
        // theirs change.
        apps::ask(&scheme, light, &family, &setting.apps);
        let to = scheme.side(light).theme.clone();
        if to != self.theme_to {
            info!(scheme = %setting.scheme, light, "colour scheme");
            self.theme_from = fade.then(|| (self.theme.clone(), Instant::now()));
            if !fade {
                self.theme = to.clone();
            }
            self.theme_to = to;
            self.redraw = Redraw::Everything;
        }
        self.follow_windows();
    }

    /// Hyprland's window looks follow the first monitor's settings and its
    /// frame, as the scheme does, in the scheme's colours as they are once
    /// it has crossed over: asked after every change of any of them, which
    /// all come through [`Shell::retheme`].
    fn follow_windows(&self) {
        let Some(first) = self.monitors.keys().min_by_key(|id| id.0) else {
            return;
        };
        let m = &self.monitors[first];
        let frame = m.screen.frame.as_ref();
        crate::windows::configure(crate::windows::values(
            &m.config.hyprland,
            frame,
            &self.theme_to,
        ));
    }

    /// Steps the crossing over from one scheme to another. The surfaces in
    /// between are drawn at the compositor's frames, which
    /// [`App::animating`] asks for while it lasts, rather than at every ask
    /// of [`App::to_redraw`], which comes two or three times a frame. Only
    /// its end asks for every surface, for the last colours, since the last
    /// frame may have come before it.
    ///
    /// [`App::animating`]: engine::App::animating
    /// [`App::to_redraw`]: engine::App::to_redraw
    fn step_theme(&mut self) {
        let Some((from, since)) = &self.theme_from else {
            return;
        };
        let t = since.elapsed().as_secs_f32() / crate::theme::FADE.as_secs_f32();
        if t >= 1.0 {
            self.theme = self.theme_to.clone();
            self.theme_from = None;
            self.redraw = Redraw::Everything;
        } else {
            self.theme = from.toward(&self.theme_to, crate::motion::smoothstep(0.0, 1.0, t));
        }
    }

    fn redraw_also(&mut self, on: On) {
        match &mut self.redraw {
            Redraw::Everything => {}
            Redraw::Surfaces(ons) if ons.contains(&on) => {}
            Redraw::Surfaces(ons) => ons.push(on),
            nothing => *nothing = Redraw::Surfaces(vec![on]),
        }
    }
}
