//! What tonish shares with the rest of the desktop: the desktop's own
//! settings, which GTK's apps follow too, and the commands it starts for
//! the user.

use std::io::{self, ErrorKind};
use std::os::unix::process::CommandExt;
use std::process::{Command, Stdio};

/// The schema of GTK's settings that holds the desktop's own, such as its
/// light or dark preference.
const INTERFACE: &str = "org.gnome.desktop.interface";

/// The key of [`INTERFACE`] that holds the desktop's light or dark
/// preference, which the settings portal hands apps.
pub(crate) const COLOR_SCHEME: &str = "color-scheme";

/// [`COLOR_SCHEME`]'s value that prefers the light side where `light`, else
/// the one that prefers the dark side.
pub(crate) fn color_scheme(light: bool) -> &'static str {
    if light { "prefer-light" } else { "prefer-dark" }
}

/// [`COLOR_SCHEME`]'s third value, which prefers neither side, as GNOME's
/// schema has it by default.
pub(crate) const NO_PREFERENCE: &str = "default";

/// The value of `key` in org.gnome.desktop.interface without its quotes,
/// or none where it has none or gsettings is missing. Asked through
/// gsettings, which reads it wherever the desktop keeps it, dconf or a
/// keyfile.
pub(crate) fn interface(key: &str) -> Option<String> {
    // The tests take none, as a desktop without gsettings does, such as
    // CI's: theirs would read the session of the user who runs them, whose
    // light or dark preference GTK's colours set, and the tests' theme
    // would follow it.
    if cfg!(test) {
        return None;
    }
    let out = Command::new("gsettings")
        .args(["get", INTERFACE, key])
        .output()
        .ok()
        .filter(|o| o.status.success())?;
    let value = String::from_utf8_lossy(&out.stdout);
    Some(value.trim().trim_matches('\'').to_owned()).filter(|v| !v.is_empty())
}

/// `key` in org.gnome.desktop.interface set to `value`, through gsettings,
/// as [`interface`] reads it. An error says why it couldn't, none where
/// gsettings is missing.
pub(crate) fn set_interface(key: &str, value: &str) -> Result<(), Option<String>> {
    // As if there were no gsettings, as for `interface`: the tests' would
    // change the session of the user who runs them.
    if cfg!(test) {
        return Err(None);
    }
    let out =
        crate::children::output(Command::new("gsettings").args(["set", INTERFACE, key, value]))
            .map_err(|e| {
                (e.kind() != ErrorKind::NotFound).then(|| format!("cannot run gsettings: {e}"))
            })?;
    if out.status.success() {
        Ok(())
    } else {
        Err(Some(String::from_utf8_lossy(&out.stderr).trim().to_owned()))
    }
}

/// `line` for `shell` to run as the user's, apart from tonish, as
/// [`detached`] has it.
pub(crate) fn command(shell: &str, line: &str) -> Command {
    let mut command = detached(shell);
    command.args(["-c", line]);
    command
}

/// `program`, to run apart from tonish. Without the EGL vendor tonish chose
/// for itself, which is no business of the programs it starts, and out of
/// tonish's process group, which a terminal's shell hangs up as tonish's
/// job when the terminal closes. Without the signals tonish blocks, or an
/// app would never hear SIGTERM.
pub(crate) fn detached(program: &str) -> Command {
    let mut command = Command::new(program);
    if let Some(name) = engine::chosen_vendor() {
        command.env_remove(name);
    }
    command.stdin(Stdio::null()).process_group(0);
    crate::children::unblocked(&mut command);
    command
}

/// Starts `command`, and waits for it on a thread of its own, which would
/// otherwise leave it a zombie once it ends. It stays out of
/// `children`, which would end it with tonish: what it starts is the user's.
pub(crate) fn start(command: &mut Command) -> io::Result<()> {
    let mut child = command.spawn()?;
    std::thread::spawn(move || child.wait());
    Ok(())
}

/// What runs a command in a terminal: `setting`, the launcher's
/// `run.terminal`, or $TERMINAL, or xterm, which X11 desktops have had
/// longest.
pub(crate) fn terminal(setting: &str) -> String {
    if !setting.is_empty() {
        return setting.into();
    }
    std::env::var("TERMINAL").unwrap_or_else(|_| "xterm".into())
}

/// `text` as one word for bash, whatever it holds.
pub(crate) fn quote(text: &str) -> String {
    format!("'{}'", text.replace('\'', "'\\''"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Neither reaches the session's settings, which a test would read the
    /// user's preference from, or change: an unknown key would be refused
    /// by a gsettings that ran.
    #[test]
    fn the_tests_never_reach_the_session_s_gsettings() {
        assert_eq!(interface("color-scheme"), None);
        assert_eq!(interface("icon-theme"), None);
        assert_eq!(set_interface("no-such-key-of-tonish-s", "x"), Err(None));
    }
}
