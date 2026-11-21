//! The update, run in a terminal of its own that the panel shows: under
//! `script`, which gives the command a pseudo-terminal and passes it what
//! tonish writes to it, so that sudo can ask for the password and pacman
//! for a yes, and what the command prints comes back over a pipe. Its
//! escape sequences, colours and the cursor's moves, are left out, but for
//! a carriage return, which pacman's progress bars draw over their line
//! with.

use std::io::{Read, Write};
use std::os::unix::process::CommandExt;
use std::process::{ChildStdin, Command, Stdio};
use std::sync::Mutex;

use tracing::{info, warn};

use super::check;
use crate::children;
use crate::sync::{self, lock};

/// The most lines kept, of the last ones.
const KEPT: usize = 400;

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Term {
    pub command: String,
    pub lines: Vec<String>,
    /// How the command ended, once it has.
    pub done: Option<i32>,
}

static TERM: Mutex<Option<Term>> = Mutex::new(None);
static INPUT: Mutex<Option<ChildStdin>> = Mutex::new(None);

pub(super) fn term() -> Option<Term> {
    lock(&TERM).clone()
}

pub(super) fn running() -> bool {
    lock(&TERM).as_ref().is_some_and(|t| t.done.is_none())
}

/// The command that updates the system: the AUR helper's, which updates
/// the repositories' packages too, or else pacman's, without asking, and
/// leaving out the packages in `ignored`.
pub(super) fn command(ignored: &[String]) -> String {
    let base = match check::aur_helper() {
        Some(helper) => format!("{helper} -Syu --noconfirm"),
        None => "sudo pacman -Syu --noconfirm".into(),
    };
    if ignored.is_empty() {
        base
    } else {
        format!("{base} --ignore {}", ignored.join(","))
    }
}

/// Starts `command`, unless one runs.
pub(super) fn run(command: &str) {
    if running() {
        return;
    }
    let mut c = Command::new("script");
    c.args(["-qfec", command, "/dev/null"])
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
            });
            check::tell();
            return;
        }
    };
    info!(command, "update started");
    *lock(&INPUT) = child.stdin();
    *lock(&TERM) = Some(Term {
        command: command.into(),
        lines: vec![String::new()],
        done: None,
    });
    check::tell();
    let mut out = child.stdout();
    sync::spawn("update", "the update", move || {
        let mut screen = Screen::default();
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
        info!(code, "update ended");
        *lock(&INPUT) = None;
        if let Some(t) = lock(&TERM).as_mut() {
            t.done = Some(code);
        }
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

/// Forgets a command that ended, which the panel then shows the updates
/// again in place of.
pub(super) fn dismiss() {
    let mut term = lock(&TERM);
    if term.as_ref().is_some_and(|t| t.done.is_some()) {
        *term = None;
    }
}

/// What turns the bytes the command prints into lines of text.
#[derive(Default)]
struct Screen {
    /// A character's bytes split over two reads.
    pending: Vec<u8>,
    escape: Escape,
    /// After a carriage return: the next character starts the line over.
    over: bool,
}

#[derive(Default, PartialEq)]
enum Escape {
    #[default]
    None,
    /// After ESC.
    Start,
    /// A control sequence, ESC [ up to a final letter.
    Csi,
    /// An operating system command, ESC ] up to BEL or ESC \.
    Osc,
}

impl Screen {
    fn feed(&mut self, bytes: &[u8], lines: &mut Vec<String>) {
        self.pending.extend_from_slice(bytes);
        let valid = match std::str::from_utf8(&self.pending) {
            Ok(s) => s.len(),
            Err(e) if e.error_len().is_none() => e.valid_up_to(),
            Err(_) => self.pending.len(),
        };
        let text = String::from_utf8_lossy(&self.pending[..valid]).into_owned();
        self.pending.drain(..valid);
        for c in text.chars() {
            self.char(c, lines);
        }
        if lines.len() > KEPT {
            lines.drain(..lines.len() - KEPT);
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
