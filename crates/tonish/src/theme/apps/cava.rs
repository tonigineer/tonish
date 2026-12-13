//! cava: its colours in `themes/tonish`, which its config picks, read
//! again by every running cava on SIGUSR1.

use std::process::Command;

use super::{App, Put, edit};
use crate::children;

pub(super) const APP: App = App {
    name: "cava",
    on: |a| a.cava,
    folders: &["cava"],
    put,
    reload: Some(reload),
};

const TEMPLATE: &str = include_str!("../../../../../assets/app-colours/cava/tonish");

fn put(p: &mut Put) {
    if p.file(&p.path("cava/themes/tonish"), TEMPLATE) {
        p.edit(&p.path("cava/config"), |text| Ok(text.map(pick)));
    }
}

/// cava's config picking tonish's theme in its colours, in place of
/// another. One that is missing is left so, as cava runs on its own
/// defaults without it.
fn pick(text: &str) -> String {
    edit::set(text, Some("color"), "theme", r#"theme = "tonish""#)
}

/// Every running cava, unless one runs with a config of stdin's: Noctalia's
/// `apply.sh` for cava (v5.7.0) leaves them all alone then, as a bar's
/// visualiser runs it, and this does the same.
fn reload() -> Result<(), String> {
    let out = children::output(Command::new("pgrep").args(["-ax", "cava"]))
        .map_err(|e| format!("cannot run pgrep: {e}"))?;
    let lines = String::from_utf8_lossy(&out.stdout);
    let piped = |line: &str| line.find("-p").is_some_and(|i| line[i..].contains("stdin"));
    if lines.lines().any(piped) {
        return Err("a cava reads its config from stdin".into());
    }
    super::signal("cava", "-USR1")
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
}
