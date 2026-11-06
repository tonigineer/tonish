//! What tonish shows on every monitor. The engine's questions all arrive
//! in `app.rs`, which hands each one to the file of the shell it is about.

mod app;
mod bar;
mod draw;
mod hover;
mod place;
mod reload;
mod screen;
#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use engine::{On, Output, OutputId, Redraw, SurfaceId};
use tracing::{info, warn};

use crate::changes::{self, Changes};
use crate::config::{self, Config};
use crate::fonts::Fonts;
use crate::hud::Hud;
use crate::liquid;
use crate::panel::{Component, Panel};
use crate::restart::Rebuild;
use crate::settings;
use crate::theme::Theme;
use crate::widgets::Widget;
use hover::Resting;
pub use screen::{Piece, Screen};

pub struct Shell {
    pub theme: Theme,
    /// The settings script, which runs again for every monitor.
    source: String,
    /// The chunk name the script's errors start with.
    chunk: String,
    file: Option<PathBuf>,
    /// Every monitor the engine has asked about.
    monitors: HashMap<OutputId, Monitor>,
    redraw: Redraw,
    /// The card open from a panel, from when it opens until it has folded
    /// back, and what it shows.
    popup: Option<liquid::Card>,
    content: Content,
    /// The settings panel's page and held slider, kept between openings.
    settings: settings::Settings,
    /// What the settings panel changed, over the settings.
    changes: Changes,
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
    /// Along the bar, where the settings hung as a panel before they filled
    /// the monitor, which they go back to.
    unfilled: Option<f32>,
    /// The widget the pointer rests on, on the bar, which shows its hover
    /// once it has rested there for [`HOVER`](hover::HOVER).
    resting: Option<Resting>,
    /// Where the pointer is on a widget's panel, while it is.
    panel_pointer: Option<(f32, f32)>,
    /// The switch has started what replaces tonish.
    quit: bool,
    /// The program tonish runs from, watched for a new build, where `main`
    /// asks for that.
    rebuild: Option<Rebuild>,
    /// The bar whose surface draws nothing, because the card's surface,
    /// which has shown a frame since the card opened, draws it with the
    /// card.
    carrying: Option<(OutputId, SurfaceId)>,
    /// Until when a card that has folded back waits for the bar's own
    /// surface to show the bar again before it goes, so that nothing shows
    /// no bar in between. The wait ends at once when that surface has
    /// drawn, and then at the latest, for one that never draws.
    handing_back: Option<Instant>,
}

/// The longest a folded card waits for its bar's surface.
const HANDING_BACK: Duration = Duration::from_millis(250);

/// The most frames a second for a setting's animation on the settings
/// filling the monitor, while nothing else on them moves.
const DEMO_FPS: f32 = 60.0;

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

    pub fn panel(&self, surface: SurfaceId) -> Option<&Panel> {
        self.screen.panel(self.size(), surface)
    }

    /// The widget named `name` on the panel that is surface `surface`.
    pub fn widget(&self, surface: SurfaceId, name: &str) -> Option<&dyn Widget> {
        (self.panel(surface)?.components.iter())
            .filter_map(Component::widget)
            .find(|w| w.name() == name)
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

/// What the open card shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Content {
    /// The settings panel, which a right-click on the bar opens.
    Settings,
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
            source,
            chunk: "=config.luau".into(),
            file: None,
            monitors: HashMap::new(),
            redraw: Redraw::Nothing,
            popup: None,
            content: Content::Settings,
            settings: settings::Settings::default(),
            changes: Changes::default(),
            hud: Hud::default(),
            fonts: Fonts::default(),
            tick: None,
            pointer_on: None,
            reshape: false,
            unfilled: None,
            resting: None,
            panel_pointer: None,
            quit: false,
            rebuild: None,
            carrying: None,
            handing_back: None,
        }
    }

    /// Watches the file it was read from, so that every edit applies without
    /// a restart. Only the built-in settings, which have no file, go
    /// unwatched.
    pub fn read(path: PathBuf) -> Result<Self, String> {
        let source = config::read(&path)?;
        info!(file = %path.display(), "settings read");
        // The panel's changes are its own: broken by a hand, they go, and
        // the settings come up without them, rather than not at all.
        let changes = Changes::read(&path.with_file_name(changes::FILE)).unwrap_or_else(|e| {
            warn!("leaving out the settings panel's changes: {e}");
            Changes::default()
        });
        Ok(Self {
            chunk: config::chunk(&path),
            file: Some(path),
            changes,
            ..Self::new(source)
        })
    }

    /// Restarts into a new build of `program`, the one tonish runs from,
    /// once it is installed over it.
    pub fn restart_on_rebuild(&mut self, program: PathBuf) {
        self.rebuild = Some(Rebuild::new(program));
    }

    pub fn monitor(&self, id: OutputId) -> Option<&Monitor> {
        self.monitors.get(&id)
    }

    /// Whether the settings fill the monitor and run a setting's animation.
    fn demo(&self) -> bool {
        self.content == Content::Settings
            && self.settings.animating()
            && self.popup.as_ref().is_some_and(|p| p.covers() && !p.gone())
    }

    /// The figures come after all of a monitor's other surfaces.
    fn is_hud(&self, on: On) -> bool {
        match on {
            On::Surface(out, SurfaceId(si)) => self
                .monitors
                .get(&out)
                .is_some_and(|m| self.hud_shown(m) && si == m.screen.pieces(m.size()).len()),
            On::Popup => false,
        }
    }

    fn hud_shown(&self, monitor: &Monitor) -> bool {
        self.hud.toggled.unwrap_or(monitor.config.hud.show)
    }

    /// Its next frame, after which `animating` keeps the frames coming for
    /// as long as it moves.
    fn draw_popup_again(&mut self) {
        self.redraw_also(On::Popup);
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
