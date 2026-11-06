//! The commands kept, run's after `!` and the command line's after `:`, a
//! file each in the XDG state folder, which the launcher reads as it opens
//! and writes as it runs one.

use std::path::{Path, PathBuf};

use tracing::warn;

/// The files the commands are kept in, run's and the command line's.
pub(super) const RUN: &str = "commands";
pub(super) const USED: &str = "command-line";

/// A command run: when, in seconds since 1970, and whether in a terminal.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Past {
    pub command: String,
    pub at: i64,
    pub terminal: bool,
}

/// Where the commands are kept, as the XDG spec has it for state.
#[cfg(not(test))]
fn folder() -> Option<PathBuf> {
    let state = match std::env::var_os("XDG_STATE_HOME").filter(|v| !v.is_empty()) {
        Some(dir) => PathBuf::from(dir),
        None => PathBuf::from(std::env::var_os("HOME")?).join(".local/state"),
    };
    Some(state.join("tonish"))
}

/// None in tests, which run commands through the shell, so that they never
/// read or write the user's.
#[cfg(test)]
fn folder() -> Option<PathBuf> {
    None
}

/// The commands kept in file `name`, oldest first.
pub(super) fn read(name: &str) -> Vec<Past> {
    folder().map_or_else(Vec::new, |f| read_from(&f.join(name)))
}

/// `list` kept in file `name`, for the next time the launcher opens.
pub(super) fn write(name: &str, list: &[Past]) {
    if let Some(f) = folder() {
        write_to(&f.join(name), list);
    }
}

/// A line each, `seconds<TAB>t or -<TAB>command`. A file broken by a hand
/// loses the lines it cannot read, not the rest.
fn read_from(file: &Path) -> Vec<Past> {
    let Ok(text) = std::fs::read_to_string(file) else {
        return Vec::new();
    };
    (text.lines())
        .filter_map(|line| {
            let mut parts = line.splitn(3, '\t');
            let at = parts.next()?.parse().ok()?;
            let terminal = parts.next()? == "t";
            let command = parts.next()?.to_owned();
            (!command.is_empty()).then_some(Past {
                command,
                at,
                terminal,
            })
        })
        .collect()
}

fn write_to(file: &Path, list: &[Past]) {
    let text: String = (list.iter())
        .map(|p| {
            let t = if p.terminal { "t" } else { "-" };
            // A line each, so a command typed with a newline keeps to one.
            format!("{}\t{t}\t{}\n", p.at, p.command.replace('\n', " "))
        })
        .collect();
    let written = file
        .parent()
        .map_or(Ok(()), std::fs::create_dir_all)
        .and_then(|()| std::fs::write(file, text));
    if let Err(e) = written {
        warn!(file = %file.display(), "cannot keep the commands: {e}");
    }
}

/// `command`, run at `at`, at the end of `list`, out of where it was
/// before, and the oldest past `kept` dropped.
pub(super) fn remember(list: &mut Vec<Past>, kept: usize, command: &str, terminal: bool, at: i64) {
    list.retain(|p| p.command != command);
    list.push(Past {
        command: command.to_owned(),
        at,
        terminal,
    });
    let over = list.len().saturating_sub(kept);
    list.drain(..over);
}

/// How long before `now` `at` was, both in seconds since 1970.
pub(super) fn ago(at: i64, now: i64) -> String {
    let s = (now - at).max(0);
    match s {
        0..60 => "just now".into(),
        60..3600 => format!("{} min ago", s / 60),
        3600..86400 => format!("{} h ago", s / 3600),
        _ => match s / 86400 {
            1 => "yesterday".into(),
            d => format!("{d} days ago"),
        },
    }
}

pub(super) fn now() -> i64 {
    jiff::Timestamp::now().as_second()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::Folder;

    fn past(command: &str, at: i64, terminal: bool) -> Past {
        Past {
            command: command.into(),
            at,
            terminal,
        }
    }

    #[test]
    fn what_is_written_reads_back_and_a_broken_line_is_skipped() {
        let folder = Folder::new("launcher-history");
        let file = folder.path().join("state/tonish/commands");
        let list = [past("ls -la", 10, false), past("htop", 20, true)];
        write_to(&file, &list);
        assert_eq!(read_from(&file), list);
        let text = std::fs::read_to_string(&file).unwrap();
        std::fs::write(&file, format!("broken\n12\t-\t\n{text}")).unwrap();
        assert_eq!(read_from(&file), list);
        assert_eq!(read_from(&folder.path().join("none")), []);
    }

    #[test]
    fn a_command_with_a_newline_stays_on_its_line() {
        let folder = Folder::new("launcher-newline");
        let file = folder.path().join("commands");
        write_to(&file, &[past("echo a\necho b", 1, false)]);
        assert_eq!(read_from(&file), [past("echo a echo b", 1, false)]);
    }

    #[test]
    fn a_command_run_again_moves_to_the_end_and_the_oldest_go() {
        let mut list = vec![
            past("a", 1, false),
            past("b", 2, false),
            past("c", 3, false),
        ];
        remember(&mut list, 3, "a", true, 4);
        assert_eq!(
            list,
            [past("b", 2, false), past("c", 3, false), past("a", 4, true)]
        );
        remember(&mut list, 2, "d", false, 5);
        assert_eq!(list, [past("a", 4, true), past("d", 5, false)]);
        remember(&mut list, 0, "e", false, 6);
        assert_eq!(list, []);
    }

    #[test]
    fn ago_says_how_long_ago_in_the_largest_unit() {
        let now = 1_000_000;
        assert_eq!(ago(now - 5, now), "just now");
        assert_eq!(ago(now + 5, now), "just now");
        assert_eq!(ago(now - 125, now), "2 min ago");
        assert_eq!(ago(now - 3 * 3600, now), "3 h ago");
        assert_eq!(ago(now - 86400 - 5, now), "yesterday");
        assert_eq!(ago(now - 4 * 86400, now), "4 days ago");
    }
}
