//! The switch: a button on the bar that ends tonish and starts something in
//! its place, such as another shell, for a desktop that goes back and forth
//! between them. It has no panel and answers no messages, so it is no
//! [`Widget`](super::Widget): the click is all there is to it.

use std::os::unix::process::CommandExt;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use renderer::{Point, Scene};

use super::Pen;
use crate::config;
use crate::fonts::{Family, Fonts};

/// The room on either side of its label.
const PAD: f32 = 6.0;

/// How long a command has to fail in for tonish to stay. sh gives up on a
/// misspelt name within milliseconds, and shell-switch detaches itself as
/// its first step, as fast, while a shell started directly runs on.
const FAILS_WITHIN: Duration = Duration::from_millis(300);

#[derive(Clone, Debug, PartialEq)]
pub struct Switch {
    command: String,
    label: String,
    length: f32,
    /// Its label, to the em.
    size: f32,
}

impl Switch {
    /// `None` for a blank command, which leaves the button out. Measures
    /// its label as [`Clock::new`](super::Clock::new) measures the time.
    pub fn new(
        settings: &config::Switch,
        size: f32,
        fonts: &mut Fonts,
        fit: super::Fit,
    ) -> Option<Self> {
        if settings.command.trim().is_empty() {
            return None;
        }
        let width = fonts.measure(Family::Sans, &settings.label, size);
        let (k, length) = fit.text(width, size, PAD);
        Some(Self {
            command: settings.command.clone(),
            label: settings.label.clone(),
            length,
            size: size * k,
        })
    }

    pub fn command(&self) -> &str {
        &self.command
    }

    pub fn length(&self) -> f32 {
        self.length
    }

    pub fn draw(&self, scene: &mut Scene, center: Point, pen: &mut Pen) {
        let color = pen.theme.on_surface;
        pen.text(scene, &self.label, center, self.size, color);
    }

    /// Starts the command, and waits until it has either failed, which is
    /// an error, or not, once it has run for `FAILS_WITHIN` or ended
    /// well. The shell draws nothing meanwhile, which a click that ends it
    /// can afford, and a failed command is seen before tonish is gone.
    pub fn run(&self) -> Result<(), String> {
        let mut command = Command::new("sh");
        if let Some(name) = engine::chosen_vendor() {
            command.env_remove(name);
        }
        let mut child = command
            .args(["-c", &self.command])
            .stdin(Stdio::null())
            // Out of tonish's process group, which a terminal's shell hangs
            // up as tonish's job when the terminal closes: that would end
            // the shell switched to as well.
            .process_group(0)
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
    use crate::testing::Folder;

    fn switch(command: &str) -> Option<Switch> {
        let settings = config::Switch {
            command: command.into(),
            label: "⇄".into(),
        };
        let fit = super::super::Fit::new(crate::panel::Orientation::Horizontal, 100.0);
        Switch::new(&settings, 13.0, &mut Fonts::default(), fit)
    }

    #[test]
    fn without_a_command_there_is_no_button() {
        assert_eq!(switch(" "), None);
        assert!(switch("true").unwrap().length() > 2.0 * PAD);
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
