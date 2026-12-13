//! The clipboard, for the text fields: wl-clipboard's `wl-paste` and
//! `wl-copy`, run for a key. Wayland gives a client the selection only
//! while one of its surfaces holds the keyboard, which a pinned card never
//! does, so tonish binds no `wl_data_device` of its own, and the two
//! programs serve every place alike. Each runs on a thread of its own,
//! since wl-paste waits on the compositor and on the client that holds the
//! clipboard. What it pastes is kept for the shell, which hands it to the
//! field it was for after the nudge ([`pasted`]).

use std::io::{self, Write};
use std::os::unix::process::CommandExt;
use std::process::{Command, ExitStatus, Stdio};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use tracing::{debug, warn};

use crate::children;
use crate::settings::Field;
use crate::sync::{self, lock};

/// How long wl-paste has to answer, past which the paste is lost.
const LIMIT: Duration = Duration::from_secs(1);

/// The most characters a paste puts into a field: more than any setting,
/// command, link or password takes, and few enough for the settings
/// window, which measures a field's text up to each of its characters as
/// it draws it. On an i9-13900K, the window's draw took 3 ms longer with
/// 1,024 characters in a field, and 3.6 s with 16,000, for which a paste
/// of a log would hang every bar.
const LONGEST: usize = 1024;

/// The field a paste is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum To {
    /// A field of the settings window, by its row's path and which of the
    /// row's fields it is.
    Settings(&'static str, Field),
    Launcher,
    /// The network panel's search of the VPN's countries.
    Vpn,
    /// The network panel's Wi-Fi password.
    Password,
}

impl To {
    /// What a line break pasted becomes in a field of one line: `\n` in
    /// the settings window, which reads it back as a line break, and a
    /// space elsewhere.
    fn breaks(self) -> &'static str {
        match self {
            To::Settings(..) => "\\n",
            _ => " ",
        }
    }
}

/// Every paste that came since the shell last took them: a second can come
/// before the shell wakes for the first, as while Ctrl+V is held.
static PASTED: Mutex<Vec<(To, String)>> = Mutex::new(Vec::new());
/// Set once wl-clipboard was found missing, which is warned of once a run.
static WARNED: AtomicBool = AtomicBool::new(false);

/// The clipboard under test, which pastes and copies in the process rather
/// than the user's clipboard.
#[cfg(test)]
static STAND_IN: Mutex<String> = Mutex::new(String::new());

/// Pastes the clipboard's text into field `to`, once wl-paste has given it,
/// as one line: [`pasted`] holds it for the shell after the nudge.
pub(crate) fn paste(to: To) {
    if cfg!(test) {
        #[cfg(test)]
        {
            let text = one_line(&lock(&STAND_IN), to.breaks());
            lock(&PASTED).push((to, text));
        }
        return;
    }
    sync::spawn("clipboard", "a paste", move || {
        let out = match children::output_within(&mut paste_command(), LIMIT) {
            Ok(out) => out,
            Err(e) => {
                if !missing(&e) {
                    debug!("nothing pasted: {e}");
                }
                return;
            }
        };
        // As with a clipboard that holds no text, such as a picture.
        if !out.status.success() {
            let said = String::from_utf8_lossy(&out.stderr);
            debug!(status = %out.status, "nothing pasted: {}", said.trim());
            return;
        }
        let text = one_line(&String::from_utf8_lossy(&out.stdout), to.breaks());
        debug!(characters = text.chars().count(), "clipboard pasted");
        lock(&PASTED).push((to, text));
        engine::nudge();
    });
}

/// What was pasted, and for which field, once, in the order it came.
pub(crate) fn pasted() -> Vec<(To, String)> {
    std::mem::take(&mut *lock(&PASTED))
}

/// Puts `text` on the clipboard.
pub(crate) fn copy(text: String) {
    if cfg!(test) {
        #[cfg(test)]
        {
            *lock(&STAND_IN) = text;
        }
        return;
    }
    sync::spawn("clipboard", "a copy", move || {
        match give(&mut copy_command(), &text) {
            Ok(status) if status.success() => {
                debug!(characters = text.chars().count(), "clipboard copied");
            }
            Ok(status) => debug!(status = %status, "nothing copied"),
            Err(e) if missing(&e) => {}
            Err(e) => debug!("nothing copied: {e}"),
        }
    });
}

/// Runs `command` with `text` on its input, to its end.
fn give(command: &mut Command, text: &str) -> io::Result<ExitStatus> {
    let kept = children::spawn(command.stdin(Stdio::piped()))?;
    // Dropped after the write, which closes wl-copy's input: it reads to
    // its end before it serves the clipboard.
    if let Some(mut input) = kept.stdin() {
        input.write_all(text.as_bytes())?;
    }
    kept.wait()
}

/// wl-paste, for whichever text type the clipboard offers, without the
/// line break it would add after it.
fn paste_command() -> Command {
    let mut command = Command::new("wl-paste");
    command.args(["--no-newline", "--type", "text"]);
    command
}

/// wl-copy, for text on its input. Its first process ends once it has read
/// the text, and leaves a process of its own to serve the clipboard, in a
/// process group of its own: a copy outlives tonish, as any program's
/// does, which a Ctrl+C in the terminal tonish runs in would otherwise end.
/// Its output goes nowhere, since that process would hold a pipe open.
fn copy_command() -> Command {
    let mut command = Command::new("wl-copy");
    command
        .args(["--type", "text/plain"])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0);
    command
}

/// Whether `e`, from starting wl-paste or wl-copy, says wl-clipboard is
/// missing, which is warned of once a run.
fn missing(e: &io::Error) -> bool {
    let missing = e.kind() == io::ErrorKind::NotFound;
    if missing && !WARNED.swap(true, Ordering::Relaxed) {
        warn!("the clipboard needs wl-clipboard: {e}");
    }
    missing
}

/// `text` as a field of one line holds it: its line breaks as `breaks`, its
/// tabs as spaces, without the other control characters, which no key
/// types, trimmed at both ends, and cut to [`LONGEST`] characters.
fn one_line(text: &str, breaks: &str) -> String {
    let mut line = String::new();
    let mut chars = text.trim().chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\r' if chars.peek() == Some(&'\n') => {}
            '\r' | '\n' => line.push_str(breaks),
            '\t' => line.push(' '),
            c if c.is_control() => {}
            c => line.push(c),
        }
    }
    if let Some((end, _)) = line.char_indices().nth(LONGEST) {
        line.truncate(end);
    }
    line
}

/// The clipboard as though another program had copied `text`, for the
/// tests.
#[cfg(test)]
pub(crate) fn stand_in(text: &str) {
    *lock(&STAND_IN) = text.to_owned();
}

/// The one paste asked for since the last were taken, for the tests.
#[cfg(test)]
pub(crate) fn one_paste() -> (To, String) {
    let [paste] = pasted().try_into().expect("one paste asked for");
    paste
}

/// What the tests' clipboard holds.
#[cfg(test)]
pub(crate) fn held() -> String {
    lock(&STAND_IN).clone()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::Folder;

    fn args(command: &Command) -> Vec<String> {
        (command.get_args())
            .map(|a| a.to_string_lossy().into_owned())
            .collect()
    }

    /// Taken once, so that a nudge for something else pastes nothing again.
    #[test]
    fn pasted_text_becomes_one_line() {
        let copied = "\t first line\r\nsecond\tline\nthird\u{7} line\n\n";
        assert_eq!(one_line(copied, " "), "first line second line third line");
        stand_in(copied);
        paste(To::Launcher);
        let to_launcher = (To::Launcher, "first line second line third line".to_owned());
        assert_eq!(pasted(), [to_launcher]);
        assert!(pasted().is_empty());
    }

    /// Each to its field, in the order they came.
    #[test]
    fn pastes_that_come_before_the_shell_wakes_are_all_kept() {
        stand_in("first");
        paste(To::Launcher);
        stand_in("second");
        paste(To::Vpn);
        let both = [
            (To::Launcher, "first".to_owned()),
            (To::Vpn, "second".to_owned()),
        ];
        assert_eq!(pasted(), both);
    }

    /// Between characters rather than bytes.
    #[test]
    fn a_paste_is_cut_to_1024_characters() {
        let long = "é".repeat(5000);
        assert_eq!(one_line(&long, " ").chars().count(), 1024);
        let short = "é".repeat(1024);
        assert_eq!(one_line(&short, " "), short);
    }

    /// The settings window reads `\n` back as a line break, as the clock's
    /// formats on the panel take one.
    #[test]
    fn line_breaks_become_backslash_n_in_the_settings() {
        stand_in("{:%H:%M}\r\n{:%A}\n");
        let field = To::Settings("clock.panel", Field::Row);
        paste(field);
        assert_eq!(one_paste(), (field, "{:%H:%M}\\n{:%A}".to_owned()));
        for to in [To::Launcher, To::Vpn, To::Password] {
            paste(to);
            assert_eq!(one_paste(), (to, "{:%H:%M} {:%A}".to_owned()));
        }
    }

    /// Without the line break it would add, and failing rather than
    /// pasting a picture's bytes, with a second for the compositor and the
    /// client that holds the clipboard.
    #[test]
    fn paste_runs_wl_paste_for_text_within_a_second() {
        let command = paste_command();
        assert_eq!(command.get_program(), "wl-paste");
        assert_eq!(args(&command), ["--no-newline", "--type", "text"]);
        assert_eq!(LIMIT, Duration::from_secs(1));
    }

    /// wl-copy itself would change the clipboard of the desktop the tests
    /// run on: a shell stands in for it, which writes its input to a file.
    #[test]
    fn copy_hands_wl_copy_the_text_on_its_input() {
        let command = copy_command();
        assert_eq!(command.get_program(), "wl-copy");
        assert_eq!(args(&command), ["--type", "text/plain"]);
        let folder = Folder::new("clipboard-copy");
        let file = folder.path().join("copied");
        let mut stand_in = Command::new("sh");
        stand_in.args(["-c", "cat > \"$0\"", file.to_str().unwrap()]);
        let status = give(&mut stand_in, "a line, as typed").unwrap();
        assert!(status.success());
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "a line, as typed");
    }
}
