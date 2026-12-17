//! cava: its colours in `themes/tonish`, which its config picks, read
//! again on SIGUSR1 by every running cava but one that reads its config
//! from stdin.

use std::fs;
use std::path::Path;
use std::process::Command;

use super::{Put, Target, edit};
use crate::children;

pub(super) const APP: Target = Target {
    name: "cava",
    on: |a| a.cava,
    folders: &["cava"],
    put,
    take_back,
    reload: Some(reload),
    reads_itself: None,
};

const TEMPLATE: &str = include_str!("../../../../../assets/app-colours/cava/tonish");

fn put(p: &mut Put) {
    if p.file(&p.path("cava/themes/tonish"), TEMPLATE) {
        p.edit(&p.path("cava/config"), |text| Ok(text.map(pick)));
    }
}

fn take_back(p: &mut Put) {
    let config = p.path("cava/config");
    if p.take_out(&config, |text| {
        Ok(text.and_then(|t| edit::unset(t, Some("color"), "theme", "tonish")))
    }) {
        p.remove(&p.path("cava/themes/tonish"));
    }
}

/// cava's config picking tonish's theme in its colours, in place of
/// another. One that is missing is left so, as cava runs on its own
/// defaults without it.
fn pick(text: &str) -> String {
    edit::set(text, Some("color"), "theme", r#"theme = "tonish""#)
}

/// Every running cava but those that read their config from stdin, as a
/// bar's visualiser runs it: SIGUSR1 has cava 1.0.0 open its config's path
/// again, and stdin's pipe was read to its end as it started. Each is
/// signalled by its pid, as pkill would signal all or none.
fn reload() -> Result<(), String> {
    let pids = signalled(&cavas(Path::new("/proc")))?;
    let pids = pids.iter().map(u32::to_string);
    let out = children::output(Command::new("kill").arg("-USR1").args(pids))
        .map_err(|e| format!("cannot run kill: {e}"))?;
    if out.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_owned())
    }
}

/// The pids of those of `cavas`, as [`cavas`] gives them, that [`reload`]
/// signals. An error says that none runs, or that each reads stdin.
fn signalled(cavas: &[(u32, Vec<String>)]) -> Result<Vec<u32>, String> {
    if cavas.is_empty() {
        return Err("no cava runs".into());
    }
    let pids: Vec<u32> = (cavas.iter())
        .filter(|(_, argv)| !reads_stdin(argv))
        .map(|&(pid, _)| pid)
        .collect();
    if pids.is_empty() {
        return Err("every running cava reads its config from stdin".into());
    }
    Ok(pids)
}

/// Each cava under `proc`, `/proc` but in the tests, by its pid, with its
/// command line, the program first, as its `cmdline` holds it: split on
/// its NULs, so that an argument with spaces in it stays whole. A cava is
/// a process whose `comm` is `cava`, as `pkill -x` matches it.
fn cavas(proc: &Path) -> Vec<(u32, Vec<String>)> {
    let Ok(entries) = fs::read_dir(proc) else {
        return Vec::new();
    };
    (entries.flatten())
        .filter_map(|e| {
            let pid = e.file_name().to_str()?.parse().ok()?;
            let comm = fs::read_to_string(e.path().join("comm")).ok()?;
            if comm.trim_end() != "cava" {
                return None;
            }
            let cmdline = fs::read(e.path().join("cmdline")).ok()?;
            let argv = (String::from_utf8_lossy(&cmdline).split_terminator('\0'))
                .map(str::to_owned)
                .collect();
            Some((pid, argv))
        })
        .collect()
}

/// Whether the cava run with `argv` reads its config from stdin. cava has
/// no case of its own for it, so it is a path that opens stdin.
fn reads_stdin(argv: &[String]) -> bool {
    matches!(
        config_path(argv),
        Some("/dev/stdin" | "/dev/fd/0" | "/proc/self/fd/0")
    )
}

/// The path of the config that cava run with `argv`, the program first,
/// reads, as cava 1.0.0's `getopt_long(argc, argv, ":p:vh", …)` takes it
/// from `-p PATH`, `-pPATH`, `--config PATH` or `--config=PATH`, where the
/// long option may be cut short, as `--conf`, since no other of cava's
/// begins with a `c`. The last one wins, as cava keeps the last, and `--`
/// ends the options. None where none is given, and cava reads its own.
fn config_path(argv: &[String]) -> Option<&str> {
    let mut path = None;
    let mut args = argv.iter().skip(1).map(String::as_str);
    while let Some(arg) = args.next() {
        if arg == "--" {
            break;
        }
        if let Some(long) = arg.strip_prefix("--") {
            let (name, value) = match long.split_once('=') {
                Some((name, value)) => (name, Some(value)),
                None => (long, None),
            };
            if !name.is_empty() && "config".starts_with(name) {
                path = value.or_else(|| args.next());
            }
        } else if let Some(short) = arg.strip_prefix('-') {
            // `p` is the one short option that takes a value, so the rest
            // of the argument after it is its value, or else the next
            // argument.
            if let Some(at) = short.find('p') {
                let rest = &short[at + 1..];
                path = if rest.is_empty() {
                    args.next()
                } else {
                    Some(rest)
                };
            }
        }
    }
    path
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::super::colours;
    use super::*;
    use crate::testing::Folder;

    /// And one that has it gets the theme in place of another, its other
    /// colours and the sections after it as they were.
    #[test]
    fn cava_gets_a_color_section_when_it_has_none() {
        let home = Folder::new("cava-color");
        let text = "[general]\nframerate = 60\n";
        fs::create_dir_all(home.path().join("cava")).unwrap();
        fs::write(home.path().join("cava/config"), text).unwrap();
        let colours = colours("Nord");
        let mut p = Put::new("cava", home.path(), &colours, "sans-serif");
        put(&mut p);
        assert!(p.wrote && p.edited);
        let want = "[general]\nframerate = 60\n\n[color]\ntheme = \"tonish\"\n";
        assert_eq!(
            fs::read_to_string(home.path().join("cava/config")).unwrap(),
            want
        );
        assert!(home.path().join("cava/themes/tonish").is_file());
        let other = "[color]\n; theme = 'none'\ntheme = 'noctalia'\ngradient = 1\n\n[smoothing]\n";
        let want = "[color]\n; theme = 'none'\ntheme = \"tonish\"\ngradient = 1\n\n[smoothing]\n";
        assert_eq!(pick(other), want);
        let commented = "[color]\n; theme = 'none'\n[smoothing]\n";
        let want = "[color]\ntheme = \"tonish\"\n; theme = 'none'\n[smoothing]\n";
        assert_eq!(pick(commented), want);
    }

    fn argv(args: &[&str]) -> Vec<String> {
        args.iter().map(|&a| a.to_owned()).collect()
    }

    /// The config's path that cava run with `args` reads.
    fn path(args: &[&str]) -> Option<String> {
        config_path(&argv(args)).map(str::to_owned)
    }

    #[test]
    fn cava_s_config_path_is_read_as_getopt_reads_it() {
        for args in [
            &["cava", "-p", "/dev/stdin"][..],
            &["cava", "-p/dev/stdin"],
            &["cava", "--config", "/dev/stdin"],
            &["cava", "--config=/dev/stdin"],
            &["cava", "--conf=/dev/stdin"],
        ] {
            assert_eq!(path(args).as_deref(), Some("/dev/stdin"), "{args:?}");
        }
        assert_eq!(path(&["cava", "-p", "a", "-p", "b"]).as_deref(), Some("b"));
        assert_eq!(path(&["cava", "-p", "-v"]).as_deref(), Some("-v"));
        assert_eq!(path(&["cava", "--", "-p", "/dev/stdin"]), None);
        assert_eq!(path(&["cava"]), None);
    }

    /// Though each command line holds `-p` and `stdin`, which a search of
    /// the whole line for them would take for a config read from stdin.
    #[test]
    fn a_cava_whose_path_holds_stdin_and_p_does_not_read_stdin() {
        let stdin = |args: &[&str]| reads_stdin(&argv(args));
        assert!(!stdin(&["cava", "-p", "/home/u/-p/stdin.conf"]));
        assert!(!stdin(&["/opt/-p-stdin/cava"]));
        assert!(stdin(&["cava", "-p", "/dev/fd/0"]));
        assert!(stdin(&["cava", "--config=/proc/self/fd/0"]));
    }

    /// By `comm`, as `pkill -x` matches it, rather than by the command
    /// line, which another program may name it in.
    #[test]
    fn the_running_cavas_are_read_from_proc() {
        let proc = Folder::new("cava-proc");
        let process = |name: &str, comm: &str, cmdline: &str| {
            let dir = proc.path().join(name);
            fs::create_dir_all(&dir).unwrap();
            fs::write(dir.join("comm"), format!("{comm}\n")).unwrap();
            fs::write(dir.join("cmdline"), cmdline).unwrap();
        };
        process("41", "cava", "cava\0-p\0/home/u/my configs/cava\0");
        process("42", "cavalier", "cavalier\0");
        process("43", "bash", "bash\0-c\0cava\0");
        process("self", "cava", "cava\0");
        let want = argv(&["cava", "-p", "/home/u/my configs/cava"]);
        assert_eq!(cavas(proc.path()), [(41, want)]);
    }

    /// A bar's visualiser runs one from stdin, which would read an empty
    /// stdin, while one in a terminal beside it changes with the colours.
    #[test]
    fn every_cava_but_one_that_reads_stdin_is_reloaded() {
        let visualiser = (7, argv(&["cava", "-p", "/dev/stdin"]));
        let terminal = (9, argv(&["cava"]));
        assert_eq!(signalled(&[visualiser.clone(), terminal]), Ok(vec![9]));
        let only_stdin = "every running cava reads its config from stdin";
        assert_eq!(signalled(&[visualiser]), Err(only_stdin.into()));
        assert_eq!(signalled(&[]), Err("no cava runs".into()));
    }

    /// Its other colours and sections stay byte for byte.
    #[test]
    fn cava_switched_off_loses_its_theme_line_and_file() {
        let home = Folder::new("cava-take-back");
        let text = "[general]\nframerate = 60\n\n[color]\ngradient = 1\n\n[smoothing]\nnoise_reduction = 77\n";
        let config = home.path().join("cava/config");
        fs::create_dir_all(config.parent().unwrap()).unwrap();
        fs::write(&config, text).unwrap();
        let colours = colours("Nord");
        put(&mut Put::new("cava", home.path(), &colours, "sans-serif"));
        assert_ne!(fs::read_to_string(&config).unwrap(), text);
        let mut p = Put::new("cava", home.path(), &colours, "sans-serif");
        take_back(&mut p);
        assert!(p.wrote && p.edited);
        assert_eq!(fs::read_to_string(&config).unwrap(), text);
        assert!(!home.path().join("cava/themes/tonish").exists());
    }
}
