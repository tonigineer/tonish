//! A new build installed over the program tonish runs from replaces it at
//! once, as `just install` does, without a restart by hand. The shell
//! watches the program as it watches the settings, quits once the program
//! has stayed as it is for a moment, and `main` then starts the new build
//! in the same process, which keeps its place among the session's
//! processes and the arguments it was started with.

use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use tracing::info;

/// How long a changed program stays as it is before tonish restarts into
/// it: an install writes it in several steps.
const QUIET: Duration = Duration::from_millis(600);

/// Set as tonish quits for a new build, which `main` then starts.
static REQUESTED: AtomicBool = AtomicBool::new(false);

/// The program tonish runs from, and when it last changed.
#[derive(Debug)]
pub struct Rebuild {
    program: PathBuf,
    changed: Option<Instant>,
    /// The restart was due, but waits for the system's update to end.
    held: bool,
}

impl Rebuild {
    pub fn new(program: PathBuf) -> Self {
        Self {
            program,
            changed: None,
            held: false,
        }
    }

    pub fn program(&self) -> &Path {
        &self.program
    }

    pub fn changed(&mut self, now: Instant) {
        self.changed = Some(now);
        self.held = false;
    }

    /// When to look again whether the program has stayed as it is: not
    /// while an update holds the restart back, whose end wakes the shell.
    pub fn due(&self) -> Option<Instant> {
        self.changed.filter(|_| !self.held).map(|t| t + QUIET)
    }

    /// Whether to restart now: the program changed, has stayed as it is
    /// since, and can run. The change is forgotten once due either way, so
    /// that a program left half written, or gone, waits for the next.
    ///
    /// While the system's update runs, `updating`, the restart waits for
    /// it: the new build would inherit the update's terminal without
    /// knowing it, and stopping it would leave pacman halfway. A rebuild
    /// in the middle of an update is the likely case while developing.
    pub fn ready(&mut self, now: Instant, updating: bool) -> bool {
        if self.changed.is_none_or(|t| now < t + QUIET) {
            return false;
        }
        if updating {
            if !self.held {
                info!("restart waits for the update to end");
                self.held = true;
            }
            return false;
        }
        self.held = false;
        self.changed = None;
        runs(&self.program)
    }
}

/// Whether `program` is a whole file that can run: not one an install has
/// only begun, or left behind empty.
fn runs(program: &Path) -> bool {
    std::fs::metadata(program)
        .is_ok_and(|m| m.is_file() && m.len() > 0 && m.permissions().mode() & 0o111 != 0)
}

/// Asks `main` to start the new build once tonish has shut down.
pub fn request() {
    REQUESTED.store(true, Ordering::SeqCst);
}

pub fn requested() -> bool {
    REQUESTED.load(Ordering::SeqCst)
}

/// Starts `program` in place of this process, with the arguments this one
/// was started with. Returns only if it cannot.
pub fn exec(program: &Path) -> std::io::Error {
    let mut command = Command::new(program);
    if let Some(name) = engine::chosen_vendor() {
        command.env_remove(name);
    }
    command.args(std::env::args_os().skip(1)).exec()
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;
    use crate::testing::Folder;

    fn program(folder: &Folder, bytes: &[u8], mode: u32) -> PathBuf {
        let path = folder.path().join("tonish");
        fs::write(&path, bytes).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(mode)).unwrap();
        path
    }

    #[test]
    fn a_new_build_restarts_once_it_has_stayed_as_it_is() {
        let folder = Folder::new("rebuild-new");
        let mut r = Rebuild::new(program(&folder, b"new", 0o755));
        let t = Instant::now();
        assert!(!r.ready(t + QUIET, false), "nothing changed");
        r.changed(t);
        assert_eq!(r.due(), Some(t + QUIET));
        assert!(!r.ready(t + QUIET / 2, false));
        // Written again meanwhile, it waits from then.
        r.changed(t + QUIET / 2);
        assert!(!r.ready(t + QUIET, false));
        assert!(r.ready(t + QUIET / 2 + QUIET, false));
        assert_eq!(r.due(), None);
    }

    #[test]
    fn a_restart_waits_while_an_update_runs() {
        let folder = Folder::new("rebuild-update");
        let mut r = Rebuild::new(program(&folder, b"new", 0o755));
        let t = Instant::now();
        r.changed(t);
        assert!(!r.ready(t + QUIET, true));
        assert_eq!(
            r.due(),
            None,
            "the update's end wakes the shell, not a timer"
        );
        assert!(!r.ready(t + QUIET * 5, true), "for as long as it runs");
        assert!(r.ready(t + QUIET * 5, false), "and no longer");
        assert_eq!(r.due(), None);
        // A build installed meanwhile waits for the quiet again.
        r.changed(t);
        assert!(!r.ready(t + QUIET, true));
        r.changed(t + QUIET);
        assert_eq!(r.due(), Some(t + QUIET * 2));
        assert!(!r.ready(t + QUIET, false));
    }

    #[test]
    fn a_program_left_empty_or_that_cannot_run_restarts_nothing() {
        let folder = Folder::new("rebuild-broken");
        for (bytes, mode) in [(&b""[..], 0o755), (&b"new"[..], 0o644)] {
            let mut r = Rebuild::new(program(&folder, bytes, mode));
            let t = Instant::now();
            r.changed(t);
            assert!(!r.ready(t + QUIET, false), "{bytes:?} {mode:o}");
            assert_eq!(r.due(), None, "the change is forgotten");
        }
        let mut gone = Rebuild::new(folder.path().join("gone"));
        gone.changed(Instant::now());
        assert!(!gone.ready(Instant::now() + QUIET, false));
    }
}
