//! Neovim: its colours in `colors/tonish.lua`, the colour scheme "tonish",
//! which every running Neovim that shows it loads again at once, through
//! its server's socket. Neovim's config is left alone, as the user's choice
//! of scheme is theirs: they pick tonish's with `:colorscheme tonish`.
//!
//! The scheme is of the side tonish shows, rather than one for each of
//! Neovim's 'background', so that the one scheme picked follows tonish's
//! light and dark.

use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use super::{Put, Target};
use crate::children;

pub(super) const APP: Target = Target {
    name: "neovim",
    on: |a| a.neovim,
    folders: &["nvim"],
    put,
    take_back,
    reload: Some(reload),
    reads_itself: None,
};

const TEMPLATE: &str = include_str!("../../../../../assets/app-colours/neovim/tonish.lua");

/// How long a Neovim may take to answer: one waiting at a prompt answers
/// only once the prompt is gone, and would hold the thread till then.
const ANSWER: Duration = Duration::from_secs(2);

/// What each Neovim evaluates: the scheme loaded again where it shows it,
/// and where the file is still there, so that a take-back never puts an
/// error in one. `execute()` keeps the command's messages out of the reply.
const LOAD_AGAIN: &str = r#"execute('if get(g:, "colors_name", "") ==# "tonish" && !empty(globpath(&rtp, "colors/tonish.lua")) | colorscheme tonish | endif')"#;

fn put(p: &mut Put) {
    p.file(&p.path("nvim/colors/tonish.lua"), TEMPLATE);
}

/// A Neovim that shows the scheme keeps its colours until it picks
/// another, and Neovim's config may still pick it, which Neovim then can't
/// find: tonish never edits it.
fn take_back(p: &mut Put) {
    p.remove(&p.path("nvim/colors/tonish.lua"));
}

/// Every Neovim's server, in the runtime folder, is asked to load the
/// scheme again. One that refuses, as one that has ended and left its
/// socket, or that doesn't answer in time, is skipped.
fn reload() -> Result<(), String> {
    let run = std::env::var_os("XDG_RUNTIME_DIR").ok_or("XDG_RUNTIME_DIR is not set")?;
    let sockets = sockets(Path::new(&run));
    if sockets.is_empty() {
        return Err("no Neovim runs".into());
    }
    for socket in sockets {
        let mut command = Command::new("nvim");
        command
            .arg("--server")
            .arg(&socket)
            .args(["--remote-expr", LOAD_AGAIN]);
        match children::output_within(&mut command, ANSWER) {
            Err(e) if e.kind() != ErrorKind::TimedOut => {
                return Err(format!("cannot run nvim: {e}"));
            }
            _ => {}
        }
    }
    Ok(())
}

/// The sockets in runtime folder `run` that Neovim makes for its server
/// by default, `nvim.<pid>.<n>`, in their names' order. A Neovim started
/// with `NVIM_APPNAME` names its own after that name, and is left out.
fn sockets(run: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(run) else {
        return Vec::new();
    };
    let number = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    let mut sockets: Vec<PathBuf> = (entries.flatten())
        .filter(|e| {
            let name = e.file_name();
            let rest = name.to_str().and_then(|n| n.strip_prefix("nvim."));
            let parts = rest.and_then(|r| r.split_once('.'));
            parts.is_some_and(|(pid, n)| number(pid) && number(n))
        })
        .map(|e| e.path())
        .collect();
    sockets.sort();
    sockets
}

/// The roles of the template's colours, by their names in its table `c`.
#[cfg(test)]
fn table() -> Vec<(&'static str, &'static str)> {
    (TEMPLATE.lines())
        .filter_map(|line| {
            let (name, rest) = line.split_once('=')?;
            let role = rest.trim().strip_prefix("\"{{colors.")?;
            Some((name.trim(), role.split_once('.')?.0))
        })
        .collect()
}

/// The role the template gives highlight group `group`, as `["@variable"]`
/// for one with an `@`, in `field`, such as `fg`; none where it gives none.
#[cfg(test)]
pub(super) fn group_role(group: &str, field: &str) -> Option<&'static str> {
    let line = (TEMPLATE.lines()).find(|l| {
        l.split_once("= {")
            .is_some_and(|(name, _)| name.trim() == group)
    })?;
    let (_, after) = line.split_once(&format!("{field} = c."))?;
    let name = after.split([',', ' ', '}']).next()?;
    let role = table().into_iter().find(|(n, _)| *n == name);
    Some(role.unwrap_or_else(|| panic!("no c.{name}")).1)
}

#[cfg(test)]
mod tests {
    use super::super::{Colours, colours, faint, hex};
    use super::*;
    use crate::testing::Folder;
    use crate::theme::roles::contrast;

    /// `put` into `home`'s config home, with the light side shown where
    /// `shows_light`: whether it wrote.
    fn put_in(home: &Folder, shows_light: bool) -> bool {
        let colours = Colours {
            shows_light,
            ..colours("Nord")
        };
        let mut p = Put::new("neovim", home.path(), &colours, "monospace");
        put(&mut p);
        assert!(!p.edited, "Neovim's config is the user's");
        p.wrote
    }

    /// The one scheme the user picks follows tonish's light and dark.
    #[test]
    fn neovim_s_scheme_is_written_in_the_side_shown() {
        let home = Folder::new("neovim-scheme");
        fs::create_dir_all(home.path().join("nvim")).unwrap();
        let scheme = home.path().join("nvim/colors/tonish.lua");
        for (shows_light, mode) in [(false, "dark"), (true, "light")] {
            assert!(put_in(&home, shows_light));
            let text = fs::read_to_string(&scheme).unwrap();
            assert!(
                text.contains(&format!("vim.o.background = \"{mode}\"")),
                "{text}"
            );
            let shown = Colours {
                shows_light,
                ..colours("Nord")
            };
            let surface = format!("\"{}\"", hex(&shown, "surface"));
            assert!(text.contains(&surface), "{surface}");
            assert!(!put_in(&home, shows_light), "as it was");
        }
        let names: Vec<_> = (fs::read_dir(home.path().join("nvim")).unwrap())
            .map(|e| e.unwrap().file_name())
            .collect();
        assert_eq!(names, ["colors"]);
    }

    /// Once, and the config, which may still pick it, stays.
    #[test]
    fn neovim_switched_off_loses_its_scheme() {
        let home = Folder::new("neovim-take-back");
        let init = home.path().join("nvim/init.lua");
        fs::create_dir_all(init.parent().unwrap()).unwrap();
        fs::write(&init, "vim.cmd.colorscheme(\"tonish\")\n").unwrap();
        put_in(&home, false);
        let colours = colours("Nord");
        let take_back_in = || {
            let mut p = Put::new("neovim", home.path(), &colours, "monospace");
            take_back(&mut p);
            (p.wrote, p.edited)
        };
        assert_eq!(take_back_in(), (true, false));
        assert!(!home.path().join("nvim/colors/tonish.lua").exists());
        assert_eq!(take_back_in(), (false, false), "once");
        let text = fs::read_to_string(&init).unwrap();
        assert_eq!(text, "vim.cmd.colorscheme(\"tonish\")\n");
    }

    /// The names Neovim gives its servers by default, and nothing else in
    /// the runtime folder: another app's, one of a Neovim with its own
    /// `NVIM_APPNAME`, and its log.
    #[test]
    fn only_neovim_s_own_sockets_are_listed() {
        let run = Folder::new("neovim-sockets");
        for name in [
            "nvim.13.1",
            "nvim.12.0",
            "other.14.0",
            "nvim.log",
            "nvim.x.0",
            "nvim.15.",
        ] {
            fs::write(run.path().join(name), "").unwrap();
        }
        let names: Vec<_> = sockets(run.path())
            .iter()
            .map(|s| s.strip_prefix(run.path()).unwrap().to_owned())
            .collect();
        assert_eq!(names, [Path::new("nvim.12.0"), Path::new("nvim.13.1")]);
        assert_eq!(sockets(&run.path().join("gone")), Vec::<PathBuf>::new());
    }

    /// The scheme, rendered, in a Neovim with none of the user's config,
    /// files or servers: it loads without an error, names itself, and
    /// gives Normal the scheme's surface. Skipped where Neovim isn't
    /// installed.
    #[test]
    fn the_scheme_loads_in_neovim_without_an_error() {
        let folder = Folder::new("neovim-load");
        let colours = colours("Nord");
        let p = Put::new("neovim", folder.path(), &colours, "monospace");
        let text = p.render(TEMPLATE).unwrap();
        let runtime = folder.path().join("runtime");
        fs::create_dir_all(runtime.join("colors")).unwrap();
        fs::write(runtime.join("colors/tonish.lua"), text).unwrap();
        let out = folder.path().join("out");
        let report = format!(
            "call writefile([g:colors_name, &background, synIDattr(hlID('Normal'), 'bg#', 'gui'), v:errmsg], '{}')",
            out.display()
        );
        let mut nvim = Command::new("nvim");
        nvim.args(["--clean", "--headless", "-c"])
            .arg(format!("set runtimepath^={}", runtime.display()))
            .args(["-c", "colorscheme tonish", "-c", &report, "-c", "qa!"]);
        for key in [
            "XDG_CONFIG_HOME",
            "XDG_DATA_HOME",
            "XDG_STATE_HOME",
            "XDG_CACHE_HOME",
            "XDG_RUNTIME_DIR",
        ] {
            nvim.env(key, folder.path());
        }
        match children::output_within(&mut nvim, Duration::from_secs(10)) {
            Ok(done) => assert!(
                done.status.success(),
                "{}",
                String::from_utf8_lossy(&done.stderr)
            ),
            Err(e) if e.kind() == ErrorKind::NotFound => {
                eprintln!("skipped: nvim is not installed");
                return;
            }
            Err(e) => panic!("cannot run nvim: {e}"),
        }
        let report = fs::read_to_string(&out).unwrap();
        let want = format!("tonish\ndark\n{}\n\n", hex(&colours, "surface"));
        assert_eq!(report, want);
    }

    /// In skwd-wall's light side, whose terminal's yellow and cyan read at
    /// 1.2:1 on its surface, the code, the changes and the warnings read on
    /// Normal's background, and the diagnostics' underlines take their
    /// groups' colours. Neovim's terminal keeps the scheme's own colours.
    #[test]
    fn neovim_s_code_and_warnings_read_on_its_background() {
        let roles = faint().light;
        let colour = |role: &str| roles.get(role).unwrap_or_else(|| panic!("no {role}"));
        let behind = colour(group_role("Normal", "bg").unwrap());
        let groups = [
            "Comment",
            "String",
            "Character",
            "Constant",
            "Number",
            "Boolean",
            "Identifier",
            "Function",
            "Statement",
            "Keyword",
            "Operator",
            "PreProc",
            "Type",
            "Special",
            "Delimiter",
            "[\"@variable\"]",
            "Added",
            "Changed",
            "Removed",
            "WarningMsg",
            "DiagnosticWarn",
            "DiagnosticOk",
        ];
        for group in groups {
            let role = group_role(group, "fg").unwrap_or_else(|| panic!("{group}"));
            let ratio = contrast(colour(role), behind);
            assert!(ratio >= 4.5, "{group} in {role} at {ratio:.2}");
        }
        for kind in ["Error", "Warn", "Info", "Hint", "Ok"] {
            let underline = group_role(&format!("DiagnosticUnderline{kind}"), "sp");
            assert_eq!(
                underline,
                group_role(&format!("Diagnostic{kind}"), "fg"),
                "{kind}"
            );
        }
        assert_eq!(group_role("WarningMsg", "fg"), Some("text_normal_yellow"));
        let start = TEMPLATE.find("ipairs({").unwrap();
        let list = &TEMPLATE[start..start + TEMPLATE[start..].find("})").unwrap()];
        let named: Vec<_> = (list.split("c.").skip(1))
            .map(|n| n.split([',', ' ', '\n']).next().unwrap())
            .map(|n| table().into_iter().find(|(name, _)| *name == n).unwrap().1)
            .collect();
        let terminal: Vec<_> = (["normal", "bright"].iter())
            .flat_map(|b| crate::theme::schemes::ANSI.map(|c| format!("terminal_{b}_{c}")))
            .collect();
        assert_eq!(named, terminal);
    }
}
