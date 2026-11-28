//! logind, on the system bus: which of the power menu's entries the
//! machine can do, running them, and the inhibitor that keeps it awake.
//! What it can do is asked once, with every question in one go, and kept:
//! whether an entry can work at all doesn't change while tonish runs, and
//! asking again at every open would resize the menu as it grows.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Condvar, Mutex};
use std::time::Duration;

use tracing::{info, warn};
use zbus::blocking::{Connection, Proxy};
use zbus::zvariant::{OwnedFd, OwnedObjectPath};

use super::entries::Entry;
use crate::sync::{self, lock, wait};

const LOGIND: &str = "org.freedesktop.login1";
const PATH: &str = "/org/freedesktop/login1";
const MANAGER: &str = "org.freedesktop.login1.Manager";
const SESSION: &str = "org.freedesktop.login1.Session";

/// The entries logind answered `na` for, once it has answered; none
/// without logind, where every entry shows.
static LEFT_OUT: Mutex<Option<Vec<Entry>>> = Mutex::new(None);
static ANSWERED: Condvar = Condvar::new();
static ASKED: AtomicBool = AtomicBool::new(false);
static CHANGED: AtomicBool = AtomicBool::new(false);

/// What logind's manager answers whether `e` can work with, and what runs
/// it; none for Lock and Log out, which work on the session, always there.
fn methods(e: Entry) -> Option<(&'static str, &'static str)> {
    match e {
        Entry::Lock | Entry::Logout => None,
        Entry::Sleep => Some(("CanSuspend", "Suspend")),
        Entry::HybridSleep => Some(("CanHybridSleep", "HybridSleep")),
        Entry::SleepThenHibernate => Some(("CanSuspendThenHibernate", "SuspendThenHibernate")),
        Entry::Hibernate => Some(("CanHibernate", "Hibernate")),
        Entry::Restart => Some(("CanReboot", "Reboot")),
        Entry::Firmware => Some(("CanRebootToFirmwareSetup", "Reboot")),
        Entry::PowerOff => Some(("CanPowerOff", "PowerOff")),
    }
}

/// Asks logind once, on a thread, which nudges the shell when it has
/// answered. Tests ask nothing of the machine's logind, and see every
/// entry.
pub(super) fn ask() {
    if ASKED.swap(true, Ordering::SeqCst) || cfg!(test) {
        return;
    }
    sync::spawn("logind", "what the power menu can do", || {
        let left_out = match answers() {
            Ok(answers) => left_out(&answers),
            Err(e) => {
                warn!("cannot ask logind what it can do, showing every power entry: {e}");
                Vec::new()
            }
        };
        *lock(&LEFT_OUT) = Some(left_out);
        ANSWERED.notify_all();
        CHANGED.store(true, Ordering::Relaxed);
        engine::nudge();
    });
}

/// Waits for logind's answers for at most `timeout`, as a message that
/// prints them does the first time, before the thread has had them.
pub(super) fn wait_for(timeout: Duration) {
    ask();
    let left_out = lock(&LEFT_OUT);
    if left_out.is_none() {
        drop(wait(&ANSWERED, left_out, Some(timeout)));
    }
}

/// Whether the machine can do `e`, as far as logind has said.
pub(super) fn allows(e: Entry) -> bool {
    (lock(&LEFT_OUT).as_ref()).is_none_or(|out| !out.contains(&e))
}

/// Whether logind's answers came since this was last asked, which the
/// shell asks after each nudge, to fit the menu to them.
pub(crate) fn changed() -> bool {
    CHANGED.swap(false, Ordering::Relaxed)
}

/// Each entry logind is asked about, with its answer.
fn answers() -> Result<Vec<(Entry, String)>, String> {
    let c = Connection::system().map_err(|e| format!("cannot reach the system bus: {e}"))?;
    let manager = Proxy::new(&c, LOGIND, PATH, MANAGER).map_err(|e| e.to_string())?;
    (Entry::ALL.into_iter())
        .filter_map(|e| methods(e).map(|(can, _)| (e, can)))
        .map(|(e, can)| {
            let answer: String = manager.call(can, &()).map_err(|e| e.to_string())?;
            Ok((e, answer))
        })
        .collect()
}

/// The entries of `answers` that logind says the machine can't do at all,
/// `na`. Any other answer keeps its entry, `no` and `challenge` among
/// them: logind decides at the call, where polkit may ask for a password.
fn left_out(answers: &[(Entry, String)]) -> Vec<Entry> {
    (answers.iter())
        .filter(|(_, answer)| answer == "na")
        .map(|&(e, _)| e)
        .collect()
}

// ── Running ──────────────────────────────────────────────────────────────────

/// Runs `e`: Lock and Log out through the user's command where they have
/// one, `lock` or `logout`; Log out through Hyprland's `exit` where it runs;
/// the rest through logind, on a thread, since logind answers once polkit
/// has, which may ask for a password first.
pub(super) fn run(e: Entry, lock: &str, logout: &str) {
    info!(entry = %e.name(), "running the power entry");
    let command = match e {
        Entry::Lock => lock,
        Entry::Logout => logout,
        _ => "",
    };
    if !command.trim().is_empty() {
        if let Err(err) = crate::desktop::start(&mut crate::desktop::command("sh", command)) {
            warn!(entry = %e.name(), command = %command, "cannot start the power entry's command: {err}");
        }
        return;
    }
    if e == Entry::Logout && crate::hyprland::exit() {
        return;
    }
    sync::spawn("logind call", "running a power entry", move || {
        let c = match Connection::system() {
            Ok(c) => c,
            Err(err) => {
                warn!(entry = %e.name(), "cannot reach logind for the power entry: {err}");
                return;
            }
        };
        match e {
            Entry::Lock | Entry::Logout => end_session(&c, e),
            _ => {
                if let Err(err) = call(&c, e) {
                    warn!(entry = %e.name(), "logind refused the power entry: {err}");
                }
            }
        }
    });
}

/// `e` through logind's manager, allowing polkit to ask for a password.
fn call(c: &Connection, e: Entry) -> zbus::Result<()> {
    let Some((_, method)) = methods(e) else {
        return Ok(());
    };
    let manager = Proxy::new(c, LOGIND, PATH, MANAGER)?;
    if e == Entry::Firmware {
        manager.call_method("SetRebootToFirmwareSetup", &(true,))?;
    }
    manager.call_method(method, &(true,)).map(|_| ())
}

/// Locks the session tonish runs in, or ends it. `auto` is tonish's own
/// session, or the user's graphical one where tonish runs outside any, as
/// when started from a terminal, whose scope belongs to no session.
fn end_session(c: &Connection, e: Entry) {
    let manager = match Proxy::new(c, LOGIND, PATH, MANAGER) {
        Ok(m) => m,
        Err(err) => return warn!(entry = %e.name(), "logind refused the power entry: {err}"),
    };
    let path: OwnedObjectPath = match manager.call("GetSession", &("auto",)) {
        Ok(path) => path,
        Err(err) => return warn!("cannot find tonish's session to lock or end: {err}"),
    };
    let method = if e == Entry::Lock {
        "Lock"
    } else {
        "Terminate"
    };
    let done = Proxy::new(c, LOGIND, path, SESSION).and_then(|s| s.call_method(method, &()));
    if let Err(err) = done {
        warn!(entry = %e.name(), "logind refused the power entry: {err}");
    }
}

// ── Staying awake ────────────────────────────────────────────────────────────

/// What logind's `Inhibit` is asked, as `systemd-inhibit --list` shows it:
/// what to hold off, who and why, and to block rather than delay. `idle`
/// alone, as staying awake ends nothing the user asks for: a `sleep` lock
/// that blocks would stop the menu's own Sleep too.
pub(super) const IDLE: (&str, &str, &str, &str) = ("idle", "tonish", "Stay awake", "block");

/// logind's idle inhibitor, which holds until the file is closed, whatever
/// becomes of the connection to the bus.
pub(super) fn inhibit_idle() -> Result<OwnedFd, String> {
    let c = Connection::system().map_err(|e| format!("cannot reach the system bus: {e}"))?;
    let manager = Proxy::new(&c, LOGIND, PATH, MANAGER).map_err(|e| e.to_string())?;
    manager.call("Inhibit", &IDLE).map_err(|e| e.to_string())
}
