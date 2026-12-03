//! What the modules that share state with threads of their own share.

use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use tracing::warn;

/// `m`'s lock, poisoned or not: a thread that panicked while holding it
/// left the state as it was, and drawing that is better than ending.
pub(crate) fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Waits on `cv` with `guard`, for at most `timeout` where there is one,
/// poisoned or not, as [`lock`].
pub(crate) fn wait<'a, T>(
    cv: &Condvar,
    guard: MutexGuard<'a, T>,
    timeout: Option<Duration>,
) -> MutexGuard<'a, T> {
    match timeout {
        Some(t) => {
            cv.wait_timeout(guard, t)
                .unwrap_or_else(PoisonError::into_inner)
                .0
        }
        None => cv.wait(guard).unwrap_or_else(PoisonError::into_inner),
    }
}

/// Starts `work` on a thread named `name`. Where it cannot start, as when
/// the system has no threads left, what it would do goes missing, which
/// `missing` names for the log, rather than tonish ending.
pub(crate) fn spawn(name: &str, missing: &str, work: impl FnOnce() + Send + 'static) {
    let started = std::thread::Builder::new().name(name.into()).spawn(work);
    if let Err(e) = started {
        warn!(thread = %name, missing = %missing, "cannot start a thread: {e}");
    }
}
