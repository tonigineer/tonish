//! The update, run in a terminal of its own that the panel shows: under
//! `script`, which gives the command a pseudo-terminal and passes it what
//! tonish writes to it, so that sudo can ask for the password and pacman
//! for a yes, and what the command prints comes back over a pipe. Its
//! escape sequences, colours and the cursor's moves, are left out, but for
//! a carriage return, which pacman's progress bars draw over their line
//! with.
//!
//! Or in a terminal app, which tonish only waits for, to check again once
//! it closes.

use std::collections::HashMap;
use std::io::{Read, Write};
use std::os::unix::process::CommandExt;
use std::process::{ChildStdin, Command, Stdio};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use tracing::{info, warn};
use zbus::zvariant::Value;

use super::check;
use crate::children;
use crate::config::{UpdateEnd, UpdateSettings};
use crate::desktop::{self, quote};
use crate::sync::{self, lock};

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Term {
    pub command: String,
    pub lines: Vec<String>,
    /// How the command ended, once it has.
    pub done: Option<i32>,
    /// The panel's size while the terminal shows, at the shipped size: the
    /// one it had when Update was pressed, so that the press doesn't resize
    /// it, unless the settings give the terminal a size of its own. Kept
    /// here rather than on the panel, since Escape closes the panel and
    /// leaves the update running.
    pub size: (f32, f32),
}

static TERM: Mutex<Option<Term>> = Mutex::new(None);
static INPUT: Mutex<Option<ChildStdin>> = Mutex::new(None);
/// Whether the update runs in a terminal app.
static APP: AtomicBool = AtomicBool::new(false);
/// Whether an update ended well with [`UpdateEnd::Close`], for the shell
/// to close its panel, once.
static CLOSE: AtomicBool = AtomicBool::new(false);

pub(super) fn term() -> Option<Term> {
    lock(&TERM).clone()
}

pub(super) fn running() -> bool {
    lock(&TERM).as_ref().is_some_and(|t| t.done.is_none())
}

pub(super) fn in_app() -> bool {
    APP.load(Ordering::Relaxed)
}

/// Whether an update has ended well since the last time this was asked,
/// with the settings closing its panel then.
pub(super) fn to_close() -> bool {
    CLOSE.swap(false, Ordering::Relaxed)
}

/// What the panel's title and the notification say of an update that
/// ended with `code`, and what the note under the terminal says.
pub(super) fn ending(code: i32) -> (&'static str, String) {
    if code == 0 {
        ("Updated", format!("Done · exit {code}"))
    } else {
        ("The update failed", format!("Ended · exit {code}"))
    }
}

/// The command that updates the system: the settings' own, as written, or
/// else the built-in one. A command of the user's own may update more than
/// pacman's packages, so `--ignore` is not added to it.
pub(super) fn command(settings: &UpdateSettings, ignored: &[String]) -> String {
    if !settings.command.trim().is_empty() {
        return settings.command.clone();
    }
    built_in(check::aur_helper(), settings.confirm, ignored)
}

/// The AUR helper's update, `helper` where one is here, which updates the
/// repositories' packages too, or else pacman's, asking only with
/// `confirm`, and leaving out the packages in `ignored`.
fn built_in(helper: Option<&str>, confirm: bool, ignored: &[String]) -> String {
    let base = match helper {
        Some(helper) => format!("{helper} -Syu"),
        None => "sudo pacman -Syu".into(),
    };
    let base = if confirm {
        base
    } else {
        format!("{base} --noconfirm")
    };
    if ignored.is_empty() {
        base
    } else {
        format!("{base} --ignore {}", ignored.join(","))
    }
}

/// Starts `command`, unless an update runs, on a panel `size` large that
/// keeps the last `kept` lines; and once it ends, does as `settings` say.
pub(super) fn run(command: &str, settings: &UpdateSettings, size: (f32, f32), kept: usize) {
    if running() || in_app() {
        return;
    }
    let mut c = Command::new("script");
    c.args(["-qfec", command, "/dev/null"])
        // script runs the command with $SHELL, which may be fish or
        // another that reads a line as bash would not.
        .env("SHELL", "/bin/bash")
        .env("TERM", "dumb")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        // Out of tonish's process group, which a terminal's shell hangs
        // up with tonish.
        .process_group(0);
    if let Some(name) = engine::chosen_vendor() {
        c.env_remove(name);
    }
    // Apart, so that a quit leaves it to meet a closed pipe rather than
    // killing pacman halfway, and a restart waits for it instead.
    let child = match children::spawn_apart(&mut c) {
        Ok(child) => child,
        Err(e) => {
            warn!("cannot run the update: {e}");
            *lock(&TERM) = Some(Term {
                command: command.into(),
                lines: vec![format!("cannot run script: {e}")],
                done: Some(-1),
                size,
            });
            check::tell();
            return;
        }
    };
    info!(command, run = "panel", "update started");
    *lock(&INPUT) = child.stdin();
    *lock(&TERM) = Some(Term {
        command: command.into(),
        lines: vec![String::new()],
        done: None,
        size,
    });
    check::tell();
    let mut out = child.stdout();
    let (ended, notify) = (settings.ended, settings.notify);
    sync::spawn("update", "the update", move || {
        let mut screen = Screen::new(kept);
        let mut buffer = [0u8; 4096];
        while let Some(o) = out.as_mut() {
            match o.read(&mut buffer) {
                Ok(0) | Err(_) => break,
                Ok(n) => {
                    if let Some(t) = lock(&TERM).as_mut() {
                        screen.feed(&buffer[..n], &mut t.lines);
                    }
                    check::tell();
                }
            }
        }
        let code = child.wait().ok().and_then(|s| s.code()).unwrap_or(-1);
        info!(code, run = "panel", "update ended");
        finish(code, ended);
        check::tell();
        check::ask();
        if notify {
            tell_desktop(code);
        }
    });
}

/// Marks the update on the panel ended with `code`, and where it ended
/// well, does as `ended` says. One that failed stays on the terminal
/// whatever `ended` says, so that what went wrong can be read.
pub(super) fn finish(code: i32, ended: UpdateEnd) {
    *lock(&INPUT) = None;
    if let Some(t) = lock(&TERM).as_mut() {
        t.done = Some(code);
    }
    if code == 0 && ended != UpdateEnd::Stay {
        dismiss();
        if ended == UpdateEnd::Close {
            CLOSE.store(true, Ordering::Relaxed);
        }
    }
}

/// What `Notify` takes, in its order: the app, the notification it
/// replaces, the icon, the summary, the body, the actions, the hints and
/// the timeout.
type Notify = (
    &'static str,
    u32,
    &'static str,
    &'static str,
    String,
    Vec<&'static str>,
    HashMap<&'static str, Value<'static>>,
    i32,
);

/// The notification of an update that ended with `code`, replacing none,
/// with no actions, and for as long as the server keeps one, -1.
fn notification(code: i32) -> Notify {
    let (summary, body) = ending(code);
    let icon = "system-software-update";
    (
        "tonish",
        0,
        icon,
        summary,
        body,
        Vec::new(),
        HashMap::new(),
        -1,
    )
}

/// A notification of how the update ended with `code`, sent on the
/// session's bus rather than to tonish's own server, so that it reaches
/// whichever program shows them, tonish or another.
fn tell_desktop(code: i32) {
    let sent = zbus::blocking::Connection::session().and_then(|bus| {
        bus.call_method(
            Some("org.freedesktop.Notifications"),
            "/org/freedesktop/Notifications",
            Some("org.freedesktop.Notifications"),
            "Notify",
            &notification(code),
        )
    });
    if let Err(e) = sent {
        warn!("cannot send the update's notification: {e}");
    }
}

/// The line bash runs for `command` in the terminal app `terminal`, the
/// launcher's setting: the command, and then a pause, so that the app
/// stays open on what the update said until Enter. On lines of their own,
/// so that a command that ends in a comment or a `&` runs whole.
pub(super) fn app_line(command: &str, terminal: &str) -> String {
    let then = format!("{command}\necho\nread -rsp 'Press Enter to close'");
    format!(
        "{} -e bash -c {}",
        desktop::terminal(terminal),
        quote(&then)
    )
}

/// Starts `command` in the terminal app `terminal` names, unless an update
/// runs, and checks again once the app closes.
pub(super) fn open(command: &str, terminal: &str) {
    if running() || in_app() {
        return;
    }
    let mut c = desktop::command("bash", &app_line(command, terminal));
    c.stdout(Stdio::null()).stderr(Stdio::null());
    // Apart, as the panel's update is, so that a quit leaves it open; and a
    // restart waits for it, since the new build would never wait for it.
    let child = match children::spawn_apart(&mut c) {
        Ok(child) => child,
        Err(e) => {
            warn!(command, "cannot run the update in a terminal: {e}");
            return;
        }
    };
    info!(command, run = "terminal", "update started");
    APP.store(true, Ordering::Relaxed);
    check::tell();
    sync::spawn("update", "the update", move || {
        // The app's own exit code, which says nothing of the update's.
        let _ = child.wait();
        info!(run = "terminal", "update ended");
        APP.store(false, Ordering::Relaxed);
        check::tell();
        check::ask();
    });
}

/// Types `text` into the command, as a terminal would send the keys.
pub(super) fn input(text: &str) {
    if let Some(stdin) = lock(&INPUT).as_mut() {
        let _ = stdin.write_all(text.as_bytes());
        let _ = stdin.flush();
    }
}

/// Tests' terminal in place of an update's.
#[cfg(test)]
pub(super) fn stand_in(term: Option<Term>) {
    *lock(&TERM) = term;
}

/// Tests' update in a terminal app, running or not.
#[cfg(test)]
pub(super) fn stand_in_app(running: bool) {
    APP.store(running, Ordering::Relaxed);
}

/// Forgets a command that ended, which the panel then shows the updates
/// again in place of.
pub(super) fn dismiss() {
    let mut term = lock(&TERM);
    if term.as_ref().is_some_and(|t| t.done.is_some()) {
        *term = None;
    }
}

/// What turns the bytes the command prints into lines of text, the last
/// `kept` of them.
struct Screen {
    kept: usize,
    /// A character's bytes split over two reads.
    pending: Vec<u8>,
    escape: Escape,
    /// After a carriage return: the next character starts the line over.
    over: bool,
}

#[derive(PartialEq)]
enum Escape {
    None,
    /// After ESC.
    Start,
    /// A control sequence, ESC [ up to a final letter.
    Csi,
    /// An operating system command, ESC ] up to BEL or ESC \.
    Osc,
}

impl Screen {
    fn new(kept: usize) -> Self {
        Self {
            kept,
            pending: Vec::new(),
            escape: Escape::None,
            over: false,
        }
    }

    fn feed(&mut self, bytes: &[u8], lines: &mut Vec<String>) {
        self.pending.extend_from_slice(bytes);
        // What the last chunk ends with is the start of a character where more
        // bytes could still complete it, whatever bad bytes came before.
        let split = (self.pending.utf8_chunks().last())
            .map(|chunk| chunk.invalid())
            .filter(|end| std::str::from_utf8(end).is_err_and(|e| e.error_len().is_none()))
            .map_or(0, <[u8]>::len);
        let whole = self.pending.len() - split;
        let text = String::from_utf8_lossy(&self.pending[..whole]).into_owned();
        self.pending.drain(..whole);
        for c in text.chars() {
            self.char(c, lines);
        }
        if lines.len() > self.kept {
            lines.drain(..lines.len() - self.kept);
        }
    }

    fn char(&mut self, c: char, lines: &mut Vec<String>) {
        match self.escape {
            Escape::Start => {
                self.escape = match c {
                    '[' => Escape::Csi,
                    ']' => Escape::Osc,
                    _ => Escape::None,
                };
                return;
            }
            Escape::Csi => {
                if ('\u{40}'..='\u{7e}').contains(&c) {
                    self.escape = Escape::None;
                }
                return;
            }
            Escape::Osc => {
                if c == '\u{7}' || c == '\\' {
                    self.escape = Escape::None;
                }
                return;
            }
            Escape::None => {}
        }
        if lines.is_empty() {
            lines.push(String::new());
        }
        match c {
            '\u{1b}' => self.escape = Escape::Start,
            '\n' => {
                lines.push(String::new());
                self.over = false;
            }
            '\r' => self.over = true,
            '\u{8}' => {
                lines.last_mut().map(String::pop);
            }
            '\t' => lines.last_mut().unwrap().push_str("    "),
            c if c.is_control() => {}
            c => {
                let line = lines.last_mut().unwrap();
                if std::mem::take(&mut self.over) {
                    line.clear();
                }
                line.push(c);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;

    /// The shipped update with `command` and `confirm`.
    fn settings(command: &str, confirm: bool) -> UpdateSettings {
        UpdateSettings {
            command: command.into(),
            confirm,
            ..Config::default().updates.update
        }
    }

    /// pacman asks before it installs only without `--noconfirm`, and the
    /// packages left out on the panel stay out either way.
    #[test]
    fn the_blank_command_asks_only_with_confirm() {
        let ignored = ["mesa".to_owned(), "linux".to_owned()];
        assert_eq!(built_in(Some("paru"), false, &[]), "paru -Syu --noconfirm");
        assert_eq!(built_in(Some("paru"), true, &[]), "paru -Syu");
        assert_eq!(
            built_in(None, false, &ignored),
            "sudo pacman -Syu --noconfirm --ignore mesa,linux"
        );
        assert_eq!(
            built_in(None, true, &ignored),
            "sudo pacman -Syu --ignore mesa,linux"
        );
    }

    /// Whatever Confirm says, and without the packages left out, which a
    /// command that updates more than pacman's packages may not take.
    #[test]
    fn a_command_of_one_s_own_runs_as_written() {
        let own = "paru -Syu && flatpak update -y";
        let ignored = ["mesa".to_owned()];
        for confirm in [false, true] {
            assert_eq!(command(&settings(own, confirm), &ignored), own);
        }
    }

    /// The last ones, over every read, the line still being written among
    /// them.
    #[test]
    fn the_terminal_keeps_as_many_lines_as_set() {
        let mut screen = Screen::new(50);
        let mut lines = Vec::new();
        for half in [0..60, 60..120] {
            let text: String = half.map(|i| format!("line {i}\n")).collect();
            screen.feed(text.as_bytes(), &mut lines);
        }
        assert_eq!(lines.len(), 50);
        assert_eq!(
            (lines[0].as_str(), lines[48].as_str()),
            ("line 71", "line 119")
        );
        assert_eq!(lines[49], "");
    }

    /// As a command that prints a file's name in an old encoding does.
    #[test]
    fn a_character_split_over_two_reads_survives_a_bad_byte_before_it() {
        let text = b"caf\xe9 gr\xc3\xb6\xc3\x9fer";
        for cut in 0..=text.len() {
            let mut screen = Screen::new(50);
            let mut lines = Vec::new();
            screen.feed(&text[..cut], &mut lines);
            screen.feed(&text[cut..], &mut lines);
            assert_eq!(lines, ["caf\u{fffd} größer"], "cut at {cut}");
        }
    }

    /// On lines of their own, so that a comment at the command's end leaves
    /// the pause in, and quoted as one word for bash in the terminal app.
    #[test]
    fn in_a_terminal_app_the_line_runs_the_command_and_waits_for_enter() {
        let line = app_line("paru -Syu # all of it", "foot");
        let pause = "read -rsp '\\''Press Enter to close'\\''";
        assert_eq!(
            line,
            format!("foot -e bash -c 'paru -Syu # all of it\necho\n{pause}'")
        );
    }

    /// Its summary is the title the panel gives the end, and its body the
    /// note under the terminal, with the exit code, each in its place
    /// among `Notify`'s arguments.
    #[test]
    fn the_notification_says_how_the_update_ended() {
        for (code, summary, body) in [
            (0, "Updated", "Done · exit 0"),
            (1, "The update failed", "Ended · exit 1"),
        ] {
            let (app, replaces, _, said, under, actions, _, timeout) = notification(code);
            assert_eq!(
                (app, replaces, said, under.as_str()),
                ("tonish", 0, summary, body)
            );
            assert_eq!((actions.len(), timeout), (0, -1));
        }
    }
}
