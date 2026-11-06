//! Commands typed after `!`, and the apps the launcher starts, which run
//! through bash, apart from tonish.

use std::os::unix::process::CommandExt;
use std::process::{Command, Stdio};

use tracing::{debug, warn};

use super::apps::App;
use super::history::Past;

/// A row of the list for a command: the one typed, or one run before, by
/// its place in the history.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Line {
    Typed(String),
    Past(usize),
}

/// The command typed, if any, then the ones run before that hold it, those
/// that start with it first, each newest first, as many as `limit` allows:
/// all of them, for a `!` alone.
pub(super) fn lines(history: &[Past], typed: &str, limit: usize) -> Vec<Line> {
    let mut lines = Vec::new();
    if !typed.is_empty() {
        lines.push(Line::Typed(typed.to_owned()));
    }
    let q = typed.to_lowercase();
    let mut past: Vec<(bool, usize)> = (0..history.len())
        .rev()
        .filter(|&i| history[i].command != typed)
        .filter_map(|i| {
            let c = history[i].command.to_lowercase();
            c.contains(&q).then(|| (!c.starts_with(&q), i))
        })
        .collect();
    // Stable, so that each kind stays newest first.
    past.sort_by_key(|&(later, _)| later);
    lines.extend(past.into_iter().map(|(_, i)| Line::Past(i)));
    lines.truncate(limit);
    lines
}

/// What runs a command in a terminal: the setting, or $TERMINAL, or xterm,
/// which X11 desktops have had longest.
fn terminal(setting: &str) -> String {
    if !setting.is_empty() {
        return setting.into();
    }
    std::env::var("TERMINAL").unwrap_or_else(|_| "xterm".into())
}

/// The line bash runs for `app`, in a terminal where it wants one.
pub(super) fn app_line(app: &App, setting: &str) -> String {
    if app.terminal {
        format!("{} -e {}", terminal(setting), app.exec)
    } else {
        app.exec.clone()
    }
}

/// The line bash runs for `cmd`: as it is, or in a terminal that stays open
/// on a shell once the command ends, to read what it said.
pub(super) fn command_line(cmd: &str, in_terminal: bool, setting: &str) -> String {
    if in_terminal {
        let then = format!("{cmd}\nexec \"${{SHELL:-bash}}\"");
        format!("{} -e bash -c {}", terminal(setting), quote(&then))
    } else {
        cmd.to_owned()
    }
}

pub(super) fn launch(app: &App, setting: &str) {
    let line = app_line(app, setting);
    if detach(&line) {
        debug!(app = %app.name, command = %line, "launched");
    }
}

pub(super) fn run(cmd: &str, in_terminal: bool, setting: &str) {
    if detach(&command_line(cmd, in_terminal, setting)) {
        debug!(command = %cmd, in_terminal, "ran");
    }
}

/// `text` as one word for bash, whatever it holds.
fn quote(text: &str) -> String {
    format!("'{}'", text.replace('\'', "'\\''"))
}

/// Starts `line` with bash in a subshell in the background, so that bash
/// ends at once and the command belongs to no one here, as disown leaves
/// it, and goes on after tonish ends; a thread waits for bash, which would
/// otherwise stay a zombie. A subshell, on lines of its own, so that a list
/// of commands, or one that ends in a comment, goes to the background
/// whole.
fn detach(line: &str) -> bool {
    let mut command = Command::new("bash");
    // The vendor tonish chose for its own EGL is no business of the apps.
    if let Some(name) = engine::chosen_vendor() {
        command.env_remove(name);
    }
    if let Some(home) = std::env::var_os("HOME") {
        command.current_dir(home);
    }
    command
        .args(["-c", &format!("(\n{line}\n) >/dev/null 2>&1 &")])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0);
    match command.spawn() {
        Ok(mut child) => {
            std::thread::spawn(move || child.wait());
            true
        }
        Err(e) => {
            warn!(command = %line, "cannot run: {e}");
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn past(commands: &[&str]) -> Vec<Past> {
        (commands.iter().enumerate())
            .map(|(i, c)| Past {
                command: (*c).into(),
                at: i as i64,
                terminal: false,
            })
            .collect()
    }

    #[test]
    fn the_typed_command_comes_first_then_those_that_start_with_it_newest_first() {
        let history = past(&["git log", "ls", "git status", "echo git", "git"]);
        assert_eq!(
            lines(&history, "git", 10),
            [
                Line::Typed("git".into()),
                Line::Past(2),
                Line::Past(0),
                Line::Past(3)
            ]
        );
        assert_eq!(lines(&history, "git", 2).len(), 2);
    }

    #[test]
    fn a_bang_alone_lists_everything_run_newest_first() {
        let history = past(&["a", "b", "c"]);
        let all = [Line::Past(2), Line::Past(1), Line::Past(0)];
        assert_eq!(lines(&history, "", 10), all);
    }

    #[test]
    fn a_command_in_a_terminal_runs_whole_then_leaves_a_shell() {
        let line = command_line("echo 'hi'; ls", true, "kitty");
        assert_eq!(
            line,
            "kitty -e bash -c 'echo '\\''hi'\\''; ls\nexec \"${SHELL:-bash}\"'"
        );
        assert_eq!(command_line("ls -la", false, "kitty"), "ls -la");
    }
}
