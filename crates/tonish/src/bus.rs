//! A daemon on the system bus, followed by a thread of its own that reads
//! it once it is wanted and again after each burst of its signals, and
//! rests while nothing wants it. power-profiles-daemon and BlueZ are
//! followed this way, each by a [`Follower`] of its own in a `static`, and
//! keep only what they read.
//!
//! GameMode's follower in [`crate::gamemoded`] is one of its own, since
//! GameMode is on the session bus, comes and goes on it while followed, and
//! is followed on a connection that closes once nothing wants it.

use std::fmt::Display;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Condvar, Mutex, OnceLock};
use std::time::Duration;

use tracing::{debug, warn};
use zbus::MatchRule;
use zbus::blocking::{Connection, MessageIterator};

use crate::sync::{self, lock, wait};

/// What a follower does that is its daemon's own.
pub(crate) struct Daemon {
    /// As the log names it.
    pub name: &'static str,
    /// The thread's name, which the thread that reads its signals takes
    /// with " signals" after it.
    pub thread: &'static str,
    /// Reads the daemon as the thread starts, as `read` does. A daemon whose
    /// log says what it found says it here, once a start of the thread,
    /// rather than at every read after one that failed.
    pub first: fn(&Connection),
    /// Reads the daemon and keeps what it read, once it is wanted and after
    /// each burst of its signals.
    pub read: fn(&Connection),
    /// The rule its signals match, made after the first read, which may
    /// have found where it answers.
    pub signals: fn() -> zbus::Result<MatchRule<'static>>,
    /// Keeps `why` the daemon can't be read: the bus can't be reached.
    pub unreachable: fn(why: &str),
}

/// Follows a [`Daemon`] on a connection to the system bus, which it keeps
/// once it has it, while nothing wants the daemon too.
pub(crate) struct Follower {
    daemon: Daemon,
    /// Whether the thread runs: it ends where it cannot reach the bus, and
    /// starts again when the daemon is next wanted.
    running: AtomicBool,
    connection: OnceLock<Connection>,
    waiting: Mutex<Waiting>,
    wake: Condvar,
    /// Whether the log has said the bus can't be reached, which every start
    /// of the thread would otherwise say again.
    said_unreachable: AtomicBool,
}

/// What the thread waits for: a change the daemon signalled, which it reads
/// only while the daemon is wanted.
struct Waiting {
    dirty: bool,
    wanted: bool,
}

impl Follower {
    pub(crate) const fn new(daemon: Daemon) -> Self {
        Self {
            daemon,
            running: AtomicBool::new(false),
            connection: OnceLock::new(),
            waiting: Mutex::new(Waiting {
                dirty: false,
                wanted: false,
            }),
            wake: Condvar::new(),
            said_unreachable: AtomicBool::new(false),
        }
    }

    /// Follows the daemon while `wanted`, from the first time it is. While
    /// it isn't, the thread rests, and reads the signals that came
    /// meanwhile all at once when it is wanted again. A connection that
    /// failed is tried again then.
    pub(crate) fn follow(&'static self, wanted: bool) {
        let running = self.running.load(Ordering::SeqCst);
        {
            let mut w = lock(&self.waiting);
            w.dirty |= wanted && !w.wanted && running;
            w.wanted = wanted;
        }
        self.wake.notify_one();
        if wanted && !self.running.swap(true, Ordering::SeqCst) {
            self.start();
        }
    }

    /// The thread's connection, none before it has reached the bus.
    pub(crate) fn connection(&self) -> Option<Connection> {
        self.connection.get().cloned()
    }

    /// Whether the daemon is wanted, for the tests, whose thread never
    /// starts.
    #[cfg(test)]
    pub(crate) fn wanted(&self) -> bool {
        lock(&self.waiting).wanted
    }

    fn signalled(&self) {
        lock(&self.waiting).dirty = true;
        self.wake.notify_one();
    }

    /// Tests run without the machine's daemons. A check at run time rather
    /// than another `start` for them, which would leave the rest unused in
    /// their build.
    fn start(&'static self) {
        if cfg!(test) {
            return;
        }
        let d = &self.daemon;
        sync::spawn(d.thread, &format!("following {}", d.name), move || {
            let c = match Connection::system() {
                Ok(c) => c,
                Err(e) => return self.unreachable(e),
            };
            let _ = self.connection.set(c.clone());
            (d.first)(&c);
            let rule = (d.signals)();
            let listener = c.clone();
            let thread = format!("{} signals", d.thread);
            sync::spawn(&thread, &format!("{}'s signals", d.name), move || {
                let messages = rule
                    .and_then(|rule| MessageIterator::for_match_rule(rule, &listener, Some(64)));
                let messages = match messages {
                    Ok(m) => m,
                    Err(e) => {
                        warn!(daemon = %d.name, "cannot follow a daemon's signals: {e}");
                        return;
                    }
                };
                for _ in messages {
                    self.signalled();
                }
            });
            loop {
                let mut w = lock(&self.waiting);
                while !(w.dirty && w.wanted) {
                    w = wait(&self.wake, w, None);
                }
                w.dirty = false;
                drop(w);
                // A change comes as several signals: one read for them all.
                std::thread::sleep(Duration::from_millis(120));
                lock(&self.waiting).dirty = false;
                (d.read)(&c);
            }
        });
    }

    /// The bus can't be reached: the thread ends, for the next
    /// `follow(true)` to start it again. Why is kept first, so that a
    /// thread started again at once, which reaches the bus, has the last
    /// word.
    fn unreachable(&self, e: impl Display) {
        let name = self.daemon.name;
        if self.said_unreachable.swap(true, Ordering::Relaxed) {
            debug!(daemon = %name, "cannot reach the system bus: {e}");
        } else {
            warn!(daemon = %name, "cannot reach the system bus: {e}");
        }
        (self.daemon.unreachable)(&format!("cannot reach the system bus: {e}"));
        self.running.store(false, Ordering::SeqCst);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Why the stand-in last couldn't be read.
    static WHY: Mutex<Option<String>> = Mutex::new(None);

    /// A daemon the tests never reach, as their thread never starts.
    const STAND_IN: Daemon = Daemon {
        name: "the stand-in",
        thread: "stand-in",
        first: |_| {},
        read: |_| {},
        signals: || {
            MatchRule::builder()
                .sender("org.example.StandIn")
                .map(|b| b.build())
        },
        unreachable: |why| *lock(&WHY) = Some(why.to_owned()),
    };

    fn dirty(f: &Follower) -> bool {
        lock(&f.waiting).dirty
    }

    /// The signals that came while it rested are read all at once as it is
    /// wanted again; the first time, the thread reads by itself.
    #[test]
    fn a_follower_wanted_again_after_letting_go_follows_again() {
        static FOLLOWER: Follower = Follower::new(STAND_IN);
        FOLLOWER.follow(true);
        assert!(FOLLOWER.wanted() && !dirty(&FOLLOWER));
        FOLLOWER.follow(false);
        assert!(!FOLLOWER.wanted() && !dirty(&FOLLOWER));
        FOLLOWER.follow(true);
        assert!(dirty(&FOLLOWER), "for what changed while it rested");
    }

    /// The thread ends where it cannot reach the bus, with its daemon told
    /// why, and starts again the next time the daemon is wanted, not
    /// before.
    #[test]
    fn a_follower_that_cannot_reach_the_bus_tries_again_when_wanted_again() {
        static FOLLOWER: Follower = Follower::new(STAND_IN);
        let running = || FOLLOWER.running.load(Ordering::SeqCst);
        FOLLOWER.follow(true);
        assert!(running());
        FOLLOWER.unreachable("no bus");
        let why = lock(&WHY).clone();
        assert_eq!(why.as_deref(), Some("cannot reach the system bus: no bus"));
        assert!(!running());
        FOLLOWER.follow(false);
        assert!(!running(), "not while nothing wants it");
        FOLLOWER.follow(true);
        assert!(running(), "started again");
    }
}
