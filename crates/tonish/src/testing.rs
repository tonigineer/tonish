//! What the tests of several modules share.

use std::cell::RefCell;
use std::fs;
use std::path::{Path, PathBuf};

use engine::{Output, OutputId};
use jiff::Zoned;
use renderer::{Point, Scene};

use crate::config::Config;
use crate::fonts::Fonts;
use crate::icons::symbols::Symbols;
use crate::theme::Theme;
use crate::widgets::Pen;

/// A folder of one test's own under the system's temp dir, so that tests
/// running in parallel never share one, which goes when the test ends,
/// failed too.
pub(crate) struct Folder(PathBuf);

impl Folder {
    pub(crate) fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("tonish-{name}-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    pub(crate) fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Waits for `done`, as for what a thread brings, such as a face loaded
/// ahead, for ten seconds at most, and says whether it came.
pub(crate) fn until(mut done: impl FnMut() -> bool) -> bool {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while !done() {
        if std::time::Instant::now() > deadline {
            return false;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    true
}

/// 1920 × 1080 at a scale of 1.
pub(crate) fn output(id: u32, name: &str) -> Output {
    Output {
        id: OutputId(id),
        name: Some(name.into()),
        size: (1920.0, 1080.0),
        scale: 1,
        mode: None,
    }
}

pub(crate) fn covered(scene: &Scene, x: f32, y: f32) -> bool {
    (scene.shapes.iter()).any(|s| s.distance(Point::new(x, y)) < 0.0)
}

/// The readings the widgets show in the tests in place of their readers',
/// whose threads never start there: Hyprland's sample desktop, the sound
/// and the brightness of DP-1, Wi-Fi, and BlueZ's sample devices.
pub(crate) fn stand_in_readings() {
    crate::hyprland::stand_in(crate::hyprland::Desktop::sample());
    crate::widgets::sound::stand_in((0.62, false), (0.8, false));
    crate::widgets::brightness::stand_in(&[("DP-1", Some(50))]);
    crate::widgets::network::show_wifi(70);
    crate::widgets::bluetooth::stand_in();
}

thread_local! {
    /// Loaded once a thread, since fontconfig runs as a program of its own.
    static FONTS: RefCell<Fonts> = RefCell::new(Fonts::default());
    /// Once a thread, since the shipped file runs in Luau.
    static SHIPPED_ICONS: Symbols = Symbols::from_config(&Config::default());
}

/// `draw` with a pen in the built-in theme at the time now, in the fonts of
/// the tests on its thread, which a test that chooses a font leaves chosen,
/// and with the shipped badges.
pub(crate) fn with_pen<R>(draw: impl FnOnce(&mut Pen) -> R) -> R {
    let shipped = SHIPPED_ICONS.with(Symbols::clone);
    FONTS.with_borrow_mut(|fonts| {
        let theme = Theme::builtin();
        let now = Zoned::now();
        draw(&mut Pen {
            fonts,
            theme: &theme,
            scale: 1.0,
            now: &now,
            controls: crate::config::Controls {
                slider: crate::looks::Look::Soft,
                toggle: crate::looks::Look::Soft,
                choice: crate::looks::Look::Soft,
            },
            icons: Symbols {
                set: crate::icons::sets::IconSet::Tonish,
                style: crate::icons::symbols::IconStyle::Line,
                side: crate::fonts::SHIPPED,
                color: "text".into(),
                ..shipped
            },
        })
    })
}
