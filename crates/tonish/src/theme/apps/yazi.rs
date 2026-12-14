//! yazi: its colours as the flavour `tonish.yazi`, which `theme.toml`
//! picks for both the dark and the light, read again by every running yazi
//! at `ya emit-to 0 app:theme`.

use std::process::Command;
use std::time::Duration;

use super::{Put, Target, edit};
use crate::children;

pub(super) const APP: Target = Target {
    name: "yazi",
    on: |a| a.yazi,
    folders: &["yazi"],
    put,
    reload: Some(reload),
};

const FLAVOR: &str = include_str!("../../../../../assets/app-colours/yazi/flavor.toml");
const TMTHEME: &str = include_str!("../../../../../assets/app-colours/yazi/tmtheme.xml");

/// How long ya may take to hand the reload to every yazi.
const ANSWER: Duration = Duration::from_secs(2);

fn put(p: &mut Put) {
    let flavor = p.path("yazi/flavors/tonish.yazi");
    let toml = p.file(&flavor.join("flavor.toml"), FLAVOR);
    let code = p.file(&flavor.join("tmtheme.xml"), TMTHEME);
    if toml && code {
        p.edit(&p.path("yazi/theme.toml"), |text| {
            pick(text.unwrap_or_default()).map(Some)
        });
    }
}

/// `theme.toml` picking tonish's flavour for the dark and the light, in
/// place of another; made where it is missing. A flavour set before the
/// first table, as `flavor = { … }` or `flavor.dark = …`, is refused: a
/// `[flavor]` would define its table again, which TOML refuses, and yazi
/// with it.
fn pick(text: &str) -> Result<String, String> {
    let top = (text.lines()).take_while(|l| !l.trim_start().starts_with('['));
    if (top.filter_map(edit::key_of)).any(|k| k == "flavor" || k.starts_with("flavor.")) {
        return Err("its flavor is set on one line, which tonish can't edit".into());
    }
    let text = edit::set(text, Some("flavor"), "dark", r#"dark = "tonish""#);
    Ok(edit::set(
        &text,
        Some("flavor"),
        "light",
        r#"light = "tonish""#,
    ))
}

/// Receiver 0 is every running yazi, and `app:theme` has each read its
/// theme and flavour again, from yazi 26.5.6 on (Noctalia's community
/// template for yazi). An older yazi refuses it, and takes the colours as
/// it starts.
fn reload() -> Result<(), String> {
    let out = children::output_within(
        Command::new("ya").args(["emit-to", "0", "app:theme"]),
        ANSWER,
    )
    .map_err(|e| format!("cannot run ya: {e}"))?;
    if out.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_owned())
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::super::colours;
    use super::*;
    use crate::testing::Folder;

    /// In place of another flavour, or in a theme.toml of its own where
    /// there is none.
    #[test]
    fn yazi_s_theme_toml_selects_tonish_for_both_modes() {
        let home = Folder::new("yazi-flavor");
        fs::create_dir_all(home.path().join("yazi")).unwrap();
        let colours = colours("Nord");
        let mut p = Put::new("yazi", home.path(), &colours, "sans-serif");
        put(&mut p);
        assert!(p.wrote && p.edited);
        let flavor = home.path().join("yazi/flavors/tonish.yazi");
        assert!(flavor.join("flavor.toml").is_file() && flavor.join("tmtheme.xml").is_file());
        let toml = fs::read_to_string(home.path().join("yazi/theme.toml")).unwrap();
        assert_eq!(toml, "[flavor]\nlight = \"tonish\"\ndark = \"tonish\"\n");
        let other = "[mgr]\ncwd = { fg = \"cyan\" }\n\n[flavor]\ndark = \"noctalia\"\nlight = \"noctalia\"\n";
        let want =
            "[mgr]\ncwd = { fg = \"cyan\" }\n\n[flavor]\ndark = \"tonish\"\nlight = \"tonish\"\n";
        assert_eq!(pick(other), Ok(want.into()));
        for inline in [
            "flavor = { dark = \"noctalia\" }\n",
            "flavor.dark = \"noctalia\"\n[mgr]\n",
        ] {
            assert!(pick(inline).is_err(), "{inline}");
        }
    }
}
