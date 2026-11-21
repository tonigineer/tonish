//! What tonish shares with the rest of the desktop: the desktop's own
//! settings, which GTK's apps follow too, and the commands it starts for
//! the user.

use std::io;
use std::os::unix::process::CommandExt;
use std::process::{Command, Stdio};

/// The value of `key` in org.gnome.desktop.interface without its quotes,
/// or none where it has none or gsettings is missing. Asked through
/// gsettings, which reads it wherever the desktop keeps it, dconf or a
/// keyfile.
pub(crate) fn interface(key: &str) -> Option<String> {
    let out = Command::new("gsettings")
        .args(["get", "org.gnome.desktop.interface", key])
        .output()
        .ok()
        .filter(|o| o.status.success())?;
    let value = String::from_utf8_lossy(&out.stdout);
    Some(value.trim().trim_matches('\'').to_owned()).filter(|v| !v.is_empty())
}

/// `line` for `shell` to run as the user's, apart from tonish. Without the
/// EGL vendor tonish chose for itself, which is no business of the
/// programs it starts, and out of tonish's process group, which a
/// terminal's shell hangs up as tonish's job when the terminal closes.
/// Without the signals tonish blocks, or an app would never hear SIGTERM.
pub(crate) fn command(shell: &str, line: &str) -> Command {
    let mut command = Command::new(shell);
    if let Some(name) = engine::chosen_vendor() {
        command.env_remove(name);
    }
    command
        .args(["-c", line])
        .stdin(Stdio::null())
        .process_group(0);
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
