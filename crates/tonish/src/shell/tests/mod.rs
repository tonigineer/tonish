mod about;
mod bar;
mod card;
mod cards;
mod carrying;
mod frame;
mod launcher;
mod messages;
mod panel;
mod reload;
mod scale;
mod theme;

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

use engine::{App, Button, Paint};
use renderer::Scene;

use super::*;
use crate::testing::{Folder, output};

fn bar() -> On {
    On::Surface(OutputId(1), SurfaceId(0))
}

/// The popup on DP-1, the tests' monitor.
const POPUP: On = On::Popup(OutputId(1));

impl Shell {
    /// The popup on DP-1, the tests' monitor.
    fn popup(&self) -> Option<engine::PopupSpec> {
        self.popups()
            .into_iter()
            .find(|p| p.parent.0 == OutputId(1))
    }
}

/// With its monitor known, as after the engine asked for its surfaces.
fn shell_on_dp1(source: &str) -> Shell {
    let mut shell = Shell::new(source.into());
    shell.surfaces(&output(1, "DP-1"));
    shell
}

const SHIPPED: &str = "return {}";

/// The shipped settings, opening from a right-click at `x` on the bar along
/// the top.
fn opening(x: f32) -> Shell {
    let mut shell = shell_on_dp1(SHIPPED);
    shell.pressed(bar(), (x, 20.0), Button::Right);
    shell
}

/// As [`opening`], a second and a half later, open and at rest.
fn opened(x: f32) -> Shell {
    let mut shell = opening(x);
    play(&mut shell, 1.5);
    shell
}

/// The settings' frames at 60 Hz for `seconds`, the last one left in the
/// returned scene.
fn play(shell: &mut Shell, seconds: f32) -> Scene {
    let mut scene = Scene::new();
    let start = Instant::now();
    for i in 0..=(seconds * 60.0) as u32 {
        let Some(spec) = shell.popup() else {
            break;
        };
        scene.clear();
        let mut paint = Paint {
            scene: &mut scene,
            size: (spec.size.0 as f32, spec.size.1 as f32),
            scale: 1.0,
            time: start + std::time::Duration::from_secs_f32(i as f32 / 60.0),
        };
        shell.draw_popup(OutputId(1), &mut paint);
    }
    scene
}

fn folding(shell: &Shell) -> bool {
    shell.popup().is_some_and(|p| !p.grab && p.input.is_empty())
}

/// Where the card is on the monitor, which takes the pointer.
fn card(shell: &Shell) -> (i32, i32, i32, i32) {
    shell.popup().unwrap().input[0]
}

/// Where the card is on the monitor now, rounded.
fn card_rect(shell: &Shell) -> (f32, f32, f32, f32) {
    let [a, b] = shell.popup.as_ref().unwrap().rect();
    let r = |v: f32| v.round();
    (r(a.x), r(a.y), r(b.x), r(b.y))
}

/// What `on`, the card's surface or one of DP-1's at its size, draws now.
fn paint(shell: &mut Shell, on: On) -> Scene {
    let size = match on {
        On::Surface(_, SurfaceId(si)) => match shell.surfaces(&output(1, "DP-1"))[si].size {
            (0, h) => (1920.0, h as f32),
            (w, 0) => (w as f32, 1080.0),
            (w, h) => (w as f32, h as f32),
        },
        On::Popup(_) => (1920.0, 1080.0),
    };
    let mut scene = Scene::new();
    let mut paint = Paint {
        scene: &mut scene,
        size,
        scale: 1.0,
        time: Instant::now(),
    };
    match on {
        On::Surface(output, surface) => shell.draw(output, surface, &mut paint),
        On::Popup(o) => shell.draw_popup(o, &mut paint),
    }
    scene
}

fn names(shell: &mut Shell) -> Vec<&'static str> {
    let specs = shell.surfaces(&output(1, "DP-1"));
    specs.iter().map(|s| s.name).collect()
}

/// The bar's surface on DP-1, wherever the frame's tiles put it.
fn panel_surface(shell: &mut Shell) -> SurfaceId {
    SurfaceId(names(shell).iter().position(|n| *n == "panel").unwrap())
}

fn panel_on(shell: &mut Shell) -> On {
    On::Surface(OutputId(1), panel_surface(shell))
}

fn figures(shell: &mut Shell) -> bool {
    shell.surfaces(&output(1, "DP-1")).len() == 2
}

/// Settings in a file of their own, in a folder of their own, where the
/// settings panel's changes beside them are the test's own too.
struct Saved {
    _folder: Folder,
    path: PathBuf,
}

impl Saved {
    fn new(name: &str, text: &str) -> Self {
        let folder = Folder::new(name);
        let path = folder.path().join("config.luau");
        fs::write(&path, text).unwrap();
        Self {
            _folder: folder,
            path,
        }
    }

    fn path(&self) -> &Path {
        &self.path
    }

    /// Read from the file, with DP-1 known.
    fn shell(&self) -> Shell {
        let mut shell = Shell::read(self.path.clone()).unwrap();
        shell.surfaces(&output(1, "DP-1"));
        shell
    }

    /// Saves `text` over the settings, and returns whether that changed
    /// `shell`'s surfaces.
    fn save(&self, shell: &mut Shell, text: &str) -> bool {
        fs::write(&self.path, text).unwrap();
        shell.changed(&self.path)
    }
}
