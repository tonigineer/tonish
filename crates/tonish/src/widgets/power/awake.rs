//! Staying awake, which the power menu's switch, `tonish msg awake` and the
//! cup on the power symbol share: while it is on, nothing that waits for
//! the user to be idle acts.
//!
//! Two locks hold it, because idleness has two masters. The engine puts an
//! idle inhibitor on every surface, which an idle daemon such as hypridle
//! hears of through ext-idle-notify, but the compositor honours one only
//! while its surface shows, and a fullscreen window hides the bar. logind's
//! own inhibitor holds whatever is on the screens, and hypridle and
//! logind's `IdleAction` honour it, but an idle daemon may be set to ignore
//! it.
//!
//! It is kept in tonish's runtime folder, so that a restart of tonish, as a
//! new build brings, leaves it on, and a new session, whose runtime folder
//! is new, starts with it off, where it would be easy to forget.

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use tracing::{info, warn};
use zbus::zvariant::OwnedFd;

use super::logind;
use crate::sync::{self, lock};

const FILE: &str = "awake";

struct State {
    on: bool,
    /// logind's inhibitor, which closing the file lets go of.
    held: Option<OwnedFd>,
}

/// `None` until it is first asked, when the runtime file is read.
static STATE: Mutex<Option<State>> = Mutex::new(None);
static CHANGED: AtomicBool = AtomicBool::new(false);
/// Whether logind's refusal has been logged, which happens once.
static WARNED: AtomicBool = AtomicBool::new(false);

/// The runtime file; none in tests, which keep out of the user's.
fn file() -> Option<PathBuf> {
    (!cfg!(test)).then(|| crate::xdg::runtime_folder().join(FILE))
}

/// Whether `file` says to stay awake, as tonish reads it as it starts.
fn kept(file: &Path) -> bool {
    file.exists()
}

/// The file's being there is the state, so that nothing is left in the
/// runtime folder while it is off.
fn keep(file: &Path, on: bool) -> std::io::Result<()> {
    if on {
        return std::fs::write(file, "");
    }
    match std::fs::remove_file(file) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

fn with<T>(f: impl FnOnce(&mut State) -> T) -> T {
    let mut state = lock(&STATE);
    f(state.get_or_insert_with(|| {
        let on = file().is_some_and(|f| kept(&f));
        if on {
            info!(kept = true, "staying awake");
            inhibit();
        }
        State { on, held: None }
    }))
}

pub(crate) fn on() -> bool {
    with(|s| s.on)
}

pub(crate) fn set(on: bool) {
    let changed = with(|s| {
        if s.on == on {
            return false;
        }
        s.on = on;
        if on {
            info!("staying awake");
            inhibit();
        } else {
            info!("no longer staying awake");
            s.held = None;
        }
        true
    });
    if !changed {
        return;
    }
    if let Some(f) = file()
        && let Err(e) = keep(&f, on)
    {
        warn!(file = %f.display(), "cannot keep staying awake across a restart: {e}");
    }
    CHANGED.store(true, Ordering::Relaxed);
}

/// Whether it was turned on or off since this was last asked, which the
/// shell asks after every batch of events, to draw the cup and the switch.
pub(crate) fn changed() -> bool {
    CHANGED.swap(false, Ordering::Relaxed)
}

/// Takes logind's inhibitor on a thread, as logind may be slow to answer,
/// and keeps it only if it is still on by then: a switch turned off and on
/// meanwhile has a thread of its own on the way, whose inhibitor replaces
/// this one. Tests ask nothing of the machine's logind.
fn inhibit() {
    if cfg!(test) {
        return;
    }
    sync::spawn("logind inhibit", "logind's idle inhibitor", || {
        let held = match logind::inhibit_idle() {
            Ok(held) => held,
            Err(e) => {
                if !WARNED.swap(true, Ordering::Relaxed) {
                    warn!("logind takes no idle inhibitor: {e}");
                }
                return;
            }
        };
        if let Some(s) = lock(&STATE).as_mut().filter(|s| s.on) {
            s.held = Some(held);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::Folder;

    #[test]
    fn the_runtime_file_keeps_it_across_a_restart() {
        let folder = Folder::new("awake-restart");
        let file = folder.path().join(FILE);
        keep(&file, true).unwrap();
        assert!(kept(&file));
        keep(&file, false).unwrap();
        assert!(!file.exists(), "nothing left behind while it is off");
        assert!(!kept(&file));
        keep(&file, false).expect("off again");
    }

    /// Whose runtime folder is new, and holds no file.
    #[test]
    fn a_new_session_starts_awake_off() {
        let folder = Folder::new("awake-session");
        assert!(!kept(&folder.path().join(FILE)));
        assert!(!on());
    }

    /// Once for each change, which draws the symbol and the menu again.
    #[test]
    fn a_change_is_told_once_and_setting_it_as_it_is_is_none() {
        set(false);
        assert!(!changed());
        set(true);
        assert!(on());
        assert!(changed());
        assert!(!changed(), "told once");
        set(true);
        assert!(!changed());
    }

    /// A `sleep` lock in block mode would stop the power menu's own Sleep.
    #[test]
    fn logind_is_asked_to_inhibit_idle_alone() {
        let (what, who, why, mode) = logind::IDLE;
        assert_eq!((what, mode), ("idle", "block"));
        assert_eq!((who, why), ("tonish", "Stay awake"));
    }
}
