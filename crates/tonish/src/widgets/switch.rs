//! The switch: a button on the bar that ends tonish and starts something in
//! its place, such as another shell, for a desktop that goes back and forth
//! between them. It has no panel and answers no messages, so it is no
//! [`Widget`](super::Widget): the click is all there is to it.

use std::thread;
use std::time::{Duration, Instant};

use renderer::{Point, Scene};

use super::Pen;
use crate::config;
use crate::fonts::{Family, Fonts};
use crate::icons::symbols::{Symbol, Symbols};

/// The room on either side of its label.
const PAD: f32 = 6.0;

/// How long a command has to fail in for tonish to stay. sh gives up on a
/// misspelt name within milliseconds, and shell-switch detaches itself as
/// its first step, as fast, while a shell started directly runs on.
const FAILS_WITHIN: Duration = Duration::from_millis(300);

#[derive(Clone, Debug, PartialEq)]
pub struct Switch {
    command: String,
    /// Blank for two arrows, a symbol in the icons' style, so that a label
    /// someone set keeps showing as text.
    label: String,
    length: f32,
    /// Its label to the em, or the arrows' box, fitted to the bar.
    size: f32,
    across: f32,
}

impl Switch {
    /// `None` for a blank command, which leaves the button out. Measures
    /// its label as [`Clock::new`](super::Clock::new) measures the time.
    pub fn new(
        settings: &config::Switch,
        symbols: &Symbols,
        size: f32,
        fonts: &mut Fonts,
        fit: super::Fit,
    ) -> Option<Self> {
        if settings.command.trim().is_empty() {
            return None;
        }
        let label = settings.label.trim();
        let (length, size, across) = if label.is_empty() {
            let side = symbols.side;
            let k = fit.scale(side.max(size * super::LINE));
            let across = side.max(size * super::LINE) * k;
            ((side + 2.0 * PAD) * k, side * k, across)
        } else {
            let width = fonts.measure(Family::Sans, label, size);
            let (k, length) = fit.text(width, size, PAD);
            (length, size * k, size * k * 1.3)
        };
        Some(Self {
            command: settings.command.clone(),
            label: label.to_owned(),
            length,
            size,
            across,
        })
    }

    pub fn command(&self) -> &str {
        &self.command
    }

    pub fn length(&self) -> f32 {
        self.length
    }

    /// How far across the bar its label or its arrows reach.
    pub(crate) fn across(&self) -> f32 {
        self.across
    }

    pub fn draw(&self, scene: &mut Scene, center: Point, pen: &mut Pen) {
        if self.label.is_empty() {
            let color = pen.icons.rest(pen.theme);
            pen.icon(scene, Symbol::Swap, center, self.size, color);
            return;
        }
        let color = pen.theme.on_surface;
        pen.text(scene, &self.label, center, self.size, color);
    }

    /// Starts the command, and waits until it has either failed, which is
    /// an error, or not, once it has run for `FAILS_WITHIN` or ended
    /// well. The shell draws nothing meanwhile, which a click that ends it
    /// can afford, and a failed command is seen before tonish is gone.
    pub fn run(&self) -> Result<(), String> {
        // Apart from tonish, or the terminal tonish runs in would end the
        // shell switched to as well when it closes.
        let mut child = crate::desktop::command("sh", &self.command)
            .spawn()
            .map_err(|e| format!("cannot run sh: {e}"))?;
        let until = Instant::now() + FAILS_WITHIN;
        loop {
            match child.try_wait() {
                Ok(Some(status)) if status.success() => return Ok(()),
                Ok(Some(status)) => return Err(status.to_string()),
                Ok(None) if Instant::now() >= until => return Ok(()),
                Ok(None) => thread::sleep(Duration::from_millis(5)),
                Err(e) => return Err(e.to_string()),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::icons::symbols::drawn;
    use crate::testing::Folder;

    fn labelled(command: &str, label: &str) -> Option<Switch> {
        let settings = config::Switch {
            capsule: false,
            command: command.into(),
            label: label.into(),
        };
        let symbols = Symbols::from_config(&crate::config::Config::default());
        let fit = super::super::Fit::new(crate::panel::Orientation::Horizontal, 100.0);
        Switch::new(&settings, &symbols, 13.0, &mut Fonts::default(), fit)
    }

    fn switch(command: &str) -> Option<Switch> {
        labelled(command, "⇄")
    }

    #[test]
    fn without_a_command_there_is_no_button() {
        assert_eq!(switch(" "), None);
        assert!(switch("true").unwrap().length() > 2.0 * PAD);
    }

    /// An empty label, as shipped, is the arrows in the icons' box.
    #[test]
    fn an_empty_switch_label_draws_the_swap_symbol() {
        let arrows = labelled("true", "").unwrap();
        let ((), icons) = crate::testing::with_pen(|pen| {
            drawn(|| arrows.draw(&mut Scene::new(), Point::new(50.0, 20.0), pen))
        });
        assert_eq!(icons.len(), 1);
        assert_eq!((icons[0].symbol, icons[0].side), (Symbol::Swap, 13.0));
        assert_eq!(arrows.length(), 13.0 + 2.0 * PAD);
    }

    #[test]
    fn a_switch_label_set_draws_as_text() {
        let label = switch("true").unwrap();
        let (scene, icons) = crate::testing::with_pen(|pen| {
            drawn(|| {
                let mut scene = Scene::new();
                label.draw(&mut scene, Point::new(50.0, 20.0), pen);
                scene
            })
        });
        assert!(icons.is_empty());
        assert!(!scene.shapes.is_empty());
    }

    #[test]
    fn a_command_that_fails_at_once_is_an_error() {
        let err = switch("exit 3").unwrap().run().unwrap_err();
        assert!(err.contains('3'), "{err}");
        let err = switch("no-such-program-anywhere")
            .unwrap()
            .run()
            .unwrap_err();
        assert!(err.contains("127"), "{err}");
    }

    #[test]
    fn a_command_that_ends_well_or_runs_on_has_started() {
        let folder = Folder::new("switch");
        let done = folder.path().join("done");
        let line = format!("touch '{}'", done.display());
        assert_eq!(switch(&line).unwrap().run(), Ok(()));
        assert!(done.exists());
        let started = Instant::now();
        assert_eq!(
            switch("exec sleep 1 >/dev/null 2>&1").unwrap().run(),
            Ok(())
        );
        assert!(started.elapsed() < Duration::from_secs(1));
    }
}
