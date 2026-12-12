//! Every child tonish runs, kept in one place, so that a restart and a quit
//! can end them all. A new build started in tonish's place would inherit
//! the children without knowing them: it would never read them, as
//! `nmcli monitor` and `pactl subscribe` were left running, nor wait for
//! them, which left each a zombie once it died.
//!
//! The registry owns each child's [`Child`], so that exactly one place ever
//! waits for it: a pid that has not been waited for can't be taken by
//! another process, and so is always safe to signal.
//!
//! A death signal (`PR_SET_PDEATHSIG`) would have been simpler, but it is
//! tied to the thread that spawned the child, not to the process, so it
//! ends a child as soon as that thread ends; and a restart keeps the
//! process, where it never fires at all.

use std::io::{self, BufRead, BufReader, Read};
use std::os::unix::process::CommandExt;
use std::process::{Child, ChildStdin, ChildStdout, Command, ExitStatus, Output, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Condvar, Mutex};
use std::time::{Duration, Instant};

use tracing::debug;

use crate::sync::{self, lock};

/// How long a child has to end after SIGTERM, before SIGKILL: long enough
/// for `pactl` and `nmcli` to leave cleanly, short enough not to hold back
/// a restart.
const GRACE: Duration = Duration::from_millis(200);

static CHILDREN: Mutex<Vec<Entry>> = Mutex::new(Vec::new());

/// Set by [`stop_all`], after which nothing more is spawned: a reader that
/// starts its child again as soon as it ends would otherwise start one
/// between the stop and the restart's exec, for the new build to inherit.
static ENDING: AtomicBool = AtomicBool::new(false);

struct Entry {
    /// For the log.
    program: String,
    child: Child,
    /// Left alone by [`stop_all`].
    apart: bool,
}

/// A child in the registry. Dropping it ends the child and waits for it.
#[derive(Debug)]
pub(crate) struct Kept {
    pid: u32,
}

/// Spawns `command` into the registry, where [`stop_all`] ends it.
pub(crate) fn spawn(command: &mut Command) -> io::Result<Kept> {
    keep(command, false)
}

/// Spawns `command` into the registry, where [`stop_all`] leaves it alone:
/// for the system's update, which a restart waits for instead, and which a
/// quit leaves to meet a closed pipe, as it would if tonish were killed.
pub(crate) fn spawn_apart(command: &mut Command) -> io::Result<Kept> {
    keep(command, true)
}

fn keep(command: &mut Command, apart: bool) -> io::Result<Kept> {
    let mut children = lock(&CHILDREN);
    if ENDING.load(Ordering::SeqCst) {
        return Err(io::Error::other("tonish is ending"));
    }
    let child = unblocked(command).spawn()?;
    let pid = child.id();
    let program = command.get_program().to_string_lossy().into_owned();
    children.push(Entry {
        program,
        child,
        apart,
    });
    Ok(Kept { pid })
}

/// Runs `command` to its end, as [`Command::output`] does, with its output
/// and its errors piped and nothing for its input, while [`stop_all`] can
/// end it. A child that `stop_all` ended gives an error.
pub(crate) fn output(command: &mut Command) -> io::Result<Output> {
    run(command, None)
}

/// As [`output`], for a child that may hang, as one waiting on the network
/// does: once it has run for `limit`, it gets SIGTERM, and an error of
/// [`io::ErrorKind::TimedOut`] in place of its output.
pub(crate) fn output_within(command: &mut Command, limit: Duration) -> io::Result<Output> {
    run(command, Some(limit))
}

fn run(command: &mut Command, limit: Option<Duration>) -> io::Result<Output> {
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let kept = spawn(command)?;
    let (stdout, stderr) = (kept.with(|c| (c.stdout.take(), c.stderr.take()))).unwrap_or_default();
    let (read, done) = mpsc::channel::<()>();
    // Both at once, as `Command::output` reads them, so that a child that
    // fills the pipe of its errors never waits for the other to be read.
    // The limit's watch ends with the reading, before the wait takes the
    // child out of the registry, so that it never signals a pid that may
    // have gone to another process.
    let (out, err, late) = std::thread::scope(|s| {
        let pid = kept.pid;
        let late = limit.map(|limit| {
            s.spawn(move || {
                let late = done.recv_timeout(limit) == Err(RecvTimeoutError::Timeout);
                if late {
                    stop(pid);
                }
                late
            })
        });
        let err = s.spawn(move || read_all(stderr));
        let out = read_all(stdout);
        let err = err.join().unwrap_or_default();
        drop(read);
        let late = late.is_some_and(|l| l.join().unwrap_or(false));
        (out, err, late)
    });
    let status = kept.wait()?;
    if late {
        let program = command.get_program().to_string_lossy();
        let limit = limit.unwrap_or_default().as_secs();
        return Err(io::Error::new(
            io::ErrorKind::TimedOut,
            format!("{program} took longer than {limit} s"),
        ));
    }
    Ok(Output {
        status,
        stdout: out,
        stderr: err,
    })
}

fn read_all(pipe: Option<impl Read>) -> Vec<u8> {
    let mut bytes = Vec::new();
    if let Some(mut pipe) = pipe {
        let _ = pipe.read_to_end(&mut bytes);
    }
    bytes
}

impl Kept {
    /// What `f` makes of the child, `None` once [`stop_all`] has taken it.
    fn with<T>(&self, f: impl FnOnce(&mut Child) -> T) -> Option<T> {
        let mut children = lock(&CHILDREN);
        (children.iter_mut())
            .find(|e| e.child.id() == self.pid)
            .map(|e| f(&mut e.child))
    }

    pub(crate) fn stdout(&self) -> Option<ChildStdout> {
        self.with(|c| c.stdout.take()).flatten()
    }

    pub(crate) fn stdin(&self) -> Option<ChildStdin> {
        self.with(|c| c.stdin.take()).flatten()
    }

    /// Waits for the child to end by itself: once its output has ended,
    /// since it is out of [`stop_all`]'s reach while this waits.
    pub(crate) fn wait(self) -> io::Result<ExitStatus> {
        match self.take() {
            Some(mut child) => child.wait(),
            None => Err(io::Error::other("stopped as tonish ends")),
        }
    }

    fn take(&self) -> Option<Child> {
        let mut children = lock(&CHILDREN);
        let i = children.iter().position(|e| e.child.id() == self.pid)?;
        Some(children.swap_remove(i).child)
    }
}

impl Drop for Kept {
    fn drop(&mut self) {
        if let Some(mut child) = self.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

/// Ends every child but those spawned apart, and waits for each, so that
/// none is left behind or a zombie: before a restart and at a quit. Each
/// gets SIGTERM first, and SIGKILL after `GRACE`.
pub fn stop_all() {
    let started = Instant::now();
    let mut stopping: Vec<Entry> = {
        let mut children = lock(&CHILDREN);
        ENDING.store(true, Ordering::SeqCst);
        let (apart, stopping) = children.drain(..).partition(|e| e.apart);
        *children = apart;
        stopping
    };
    if stopping.is_empty() {
        return;
    }
    let programs: Vec<_> = stopping.iter().map(|e| e.program.clone()).collect();
    for e in &stopping {
        terminate(e.child.id());
    }
    loop {
        stopping.retain_mut(|e| matches!(e.child.try_wait(), Ok(None)));
        if stopping.is_empty() || started.elapsed() >= GRACE {
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    for e in &mut stopping {
        let _ = e.child.kill();
        let _ = e.child.wait();
    }
    debug!(
        count = programs.len(),
        programs = ?programs,
        took = ?started.elapsed(),
        "children stopped"
    );
}

/// Has `command` start with no signal blocked. The engine blocks SIGINT and
/// SIGTERM for its signalfd, on its thread and so on every thread started
/// after, and std hands a child the mask of the thread that spawns it: the
/// child then never heard SIGTERM, from [`stop_all`] or anyone else, as
/// `nmcli monitor` didn't. It costs std's posix_spawn, for a fork and exec.
pub(crate) fn unblocked(command: &mut Command) -> &mut Command {
    const SIG_SETMASK: i32 = 2;
    // SAFETY: the closure only calls `sigprocmask`, which takes no lock and
    // allocates nothing, as the child of a fork of a threaded process must.
    unsafe { command.pre_exec(|| mask(SIG_SETMASK, &SigSet([0; 16]))) }
}

/// The C library's `sigset_t`, 128 bytes in glibc and musl alike, in which
/// signal n is bit n - 1, and all zeros is empty.
#[repr(C)]
struct SigSet([u64; 16]);

/// Changes the calling thread's mask of blocked signals by `set`, as `how`
/// says: block them, unblock them, or set the mask to them.
fn mask(how: i32, set: &SigSet) -> io::Result<()> {
    unsafe extern "C" {
        fn sigprocmask(how: i32, set: *const SigSet, old: *mut SigSet) -> i32;
    }
    // SAFETY: the C library's, given a set that lives for the call and no
    // old one to write to. It is async-signal-safe, as the child between
    // fork and exec requires.
    match unsafe { sigprocmask(how, set, std::ptr::null_mut()) } {
        0 => Ok(()),
        _ => Err(io::Error::last_os_error()),
    }
}

/// Sends SIGTERM to child `pid` while it is in the registry, and so has not
/// been waited for.
fn stop(pid: u32) {
    let children = lock(&CHILDREN);
    if children.iter().any(|e| e.child.id() == pid) {
        terminate(pid);
    }
}

/// Sends SIGTERM to `pid`, which `Child` can't: its `kill` sends SIGKILL,
/// which gives no child a chance to leave cleanly.
fn terminate(pid: u32) {
    const SIGTERM: i32 = 15;
    unsafe extern "C" {
        fn kill(pid: i32, sig: i32) -> i32;
    }
    // SAFETY: the C library's, which takes any pid and signal and only
    // fails for a bad one. The pid is a child's that nobody has waited for
    // yet, so no other process can have it.
    unsafe { kill(pid as i32, SIGTERM) };
}

// ── Followers ────────────────────────────────────────────────────────────────

/// A long-lived child whose output a reader follows line by line, such as
/// `nmcli monitor` or `pactl subscribe`, which runs only while something
/// wants what it reads, such as a bar that holds the reader's widget. Its
/// thread waits in [`Follower::wait`] meanwhile, on a condition variable,
/// with no timeout.
pub(crate) struct Follower {
    state: Mutex<Following>,
    changed: Condvar,
}

struct Following {
    wanted: bool,
    /// The child running, which an unwanted reader stops. Set and cleared
    /// under the lock, before the child is waited for, so that it never
    /// names a child that has been.
    pid: Option<u32>,
}

impl Follower {
    pub(crate) const fn new() -> Self {
        Self {
            state: Mutex::new(Following {
                wanted: false,
                pid: None,
            }),
            changed: Condvar::new(),
        }
    }

    /// Whether anything wants what the child reads, such as a bar that
    /// holds its widget. While nothing does, the child is sent
    /// SIGTERM, and its thread, at the end of its output, waits for it and
    /// rests: the shell's thread only signals, and never waits. Returns
    /// whether the reader was unwanted until now, for it to start, or to
    /// catch up with what changed while it rested.
    pub(crate) fn want(&self, wanted: bool) -> bool {
        let mut s = lock(&self.state);
        let woken = wanted && !s.wanted;
        s.wanted = wanted;
        if !wanted && let Some(pid) = s.pid {
            stop(pid);
        }
        self.changed.notify_all();
        woken
    }

    pub(crate) fn wanted(&self) -> bool {
        lock(&self.state).wanted
    }

    /// Returns once something wants what the child reads.
    pub(crate) fn wait(&self) {
        let mut s = lock(&self.state);
        while !s.wanted {
            s = sync::wait(&self.changed, s, None);
        }
    }

    /// Runs `command`, its output piped, and hands each line of it to
    /// `line`, until it ends by itself or is stopped, after which it is
    /// waited for. Unwanted, it runs nothing.
    pub(crate) fn run(&self, command: &mut Command, mut line: impl FnMut(&str)) -> io::Result<()> {
        let kept = {
            let mut s = lock(&self.state);
            if !s.wanted {
                return Ok(());
            }
            let kept = spawn(command.stdout(Stdio::piped()))?;
            s.pid = Some(kept.pid);
            kept
        };
        if let Some(out) = kept.stdout() {
            for l in BufReader::new(out).lines() {
                let Ok(l) = l else {
                    break;
                };
                line(&l);
            }
        }
        lock(&self.state).pid = None;
        drop(kept);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::sync::mpsc;

    use super::*;

    /// Whether `pid` has been waited for: a zombie keeps its `/proc` entry.
    fn gone(pid: u32) -> bool {
        !Path::new(&format!("/proc/{pid}")).exists()
    }

    fn sleeping() -> Command {
        let mut command = Command::new("sleep");
        command.arg("30");
        command
    }

    /// Blocks SIGTERM on this thread and those it starts, as the engine's
    /// signalfd does on the threads tonish runs its readers on.
    fn block_sigterm() {
        const SIG_BLOCK: i32 = 0;
        let mut set = SigSet([0; 16]);
        set.0[0] = 1 << (15 - 1);
        mask(SIG_BLOCK, &set).unwrap();
    }

    #[test]
    fn a_kept_child_is_waited_when_dropped() {
        let kept = spawn(&mut sleeping()).unwrap();
        let pid = kept.pid;
        assert!(!gone(pid));
        drop(kept);
        assert!(gone(pid), "{pid} is still there, or a zombie");
        assert!(lock(&CHILDREN).is_empty());
    }

    #[test]
    fn stop_all_ends_every_kept_child_and_leaves_no_zombie() {
        let mut kept: Vec<Kept> = (0..3).map(|_| spawn(&mut sleeping()).unwrap()).collect();
        // One that ignores SIGTERM, which only the SIGKILL after it ends.
        let mut deaf = Command::new("sh");
        deaf.args(["-c", "trap '' TERM; echo deaf; exec sleep 30"])
            .stdout(Stdio::piped());
        let deaf = spawn(&mut deaf).unwrap();
        // Once its trap is set, rather than racing it.
        let mut said = String::new();
        BufReader::new(deaf.stdout().unwrap())
            .read_line(&mut said)
            .unwrap();
        assert_eq!(said, "deaf\n");
        kept.push(deaf);
        let pids: Vec<u32> = kept.iter().map(|k| k.pid).collect();
        let started = Instant::now();
        stop_all();
        let took = started.elapsed();
        for pid in pids {
            assert!(gone(pid), "{pid} is still there, or a zombie");
        }
        assert!(took >= GRACE && took < GRACE * 3, "{took:?}");
        assert!(spawn(&mut sleeping()).is_err(), "nothing starts after it");
        // The handles find nothing left to wait for.
        drop(kept);
    }

    #[test]
    fn stop_all_leaves_a_child_spawned_apart() {
        let apart = spawn_apart(&mut sleeping()).unwrap();
        let kept = spawn(&mut sleeping()).unwrap();
        stop_all();
        assert!(gone(kept.pid));
        assert!(!gone(apart.pid));
        let pid = apart.pid;
        drop(apart);
        assert!(gone(pid));
    }

    #[test]
    fn output_gives_what_the_child_printed_and_how_it_ended() {
        let mut command = Command::new("sh");
        command.args(["-c", "echo out; echo err >&2; exit 3"]);
        let out = output(&mut command).unwrap();
        assert_eq!(out.stdout, b"out\n");
        assert_eq!(out.stderr, b"err\n");
        assert_eq!(out.status.code(), Some(3));
        assert!(lock(&CHILDREN).is_empty(), "it was waited for");
    }

    /// With SIGTERM, which reaches it from a thread that blocks it, as the
    /// engine's threads do; one that ends in time gives its output.
    #[test]
    fn a_child_past_its_limit_is_ended_and_times_out() {
        block_sigterm();
        let started = Instant::now();
        let late = output_within(&mut sleeping(), Duration::from_millis(100)).unwrap_err();
        assert_eq!(late.kind(), io::ErrorKind::TimedOut);
        assert!(late.to_string().starts_with("sleep took longer than"));
        assert!(started.elapsed() < Duration::from_secs(5), "it waited");
        assert!(lock(&CHILDREN).is_empty(), "it was waited for");
        let mut command = Command::new("sh");
        command.args(["-c", "echo out; exit 3"]);
        let out = output_within(&mut command, Duration::from_secs(10)).unwrap();
        assert_eq!(
            (out.stdout, out.status.code()),
            (b"out\n".to_vec(), Some(3))
        );
    }

    #[test]
    fn a_follower_unwanted_stops_its_child_and_waits() {
        static FOLLOWER: Follower = Follower::new();
        block_sigterm();
        let (tx, rx) = mpsc::channel();
        // As a reader's thread follows `nmcli monitor`.
        std::thread::spawn(move || {
            loop {
                FOLLOWER.wait();
                let mut command = Command::new("sh");
                command.args(["-c", "echo up; exec sleep 30"]);
                let sent = FOLLOWER.run(&mut command, |l| {
                    let _ = tx.send(Some(l.to_owned()));
                });
                assert!(sent.is_ok());
                let _ = tx.send(None);
            }
        });
        let soon = Duration::from_millis(200);
        assert!(rx.recv_timeout(soon).is_err(), "unwanted, it runs nothing");
        assert!(FOLLOWER.want(true), "woken");
        assert!(!FOLLOWER.want(true), "already wanted");
        let up = rx.recv_timeout(Duration::from_secs(5));
        assert_eq!(up, Ok(Some("up".into())));
        let pid = lock(&FOLLOWER.state).pid.unwrap();
        assert!(!FOLLOWER.want(false));
        // SIGTERM ends the child, though the thread that spawned it blocks
        // SIGTERM.
        assert_eq!(rx.recv_timeout(Duration::from_secs(2)), Ok(None));
        assert!(gone(pid), "{pid} is still there, or a zombie");
        assert!(rx.recv_timeout(soon).is_err(), "it rests");
        assert!(FOLLOWER.want(true));
        let up = rx.recv_timeout(Duration::from_secs(5));
        assert_eq!(up, Ok(Some("up".into())), "until wanted again");
        FOLLOWER.want(false);
        assert_eq!(rx.recv_timeout(Duration::from_secs(2)), Ok(None));
    }
}
