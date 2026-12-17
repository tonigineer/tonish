//! yazi: its colours as the flavour `tonish.yazi`, which `theme.toml`
//! picks for both the dark and the light, read again by every running yazi
//! at `ya emit-to 0 app:theme`.

use std::fs;
use std::process::Command;
use std::time::Duration;

use super::{Put, Target, edit};
use crate::children;

pub(super) const APP: Target = Target {
    name: "yazi",
    on: |a| a.yazi,
    folders: &["yazi"],
    put,
    take_back,
    reload: Some(reload),
    reads_itself: None,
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

fn take_back(p: &mut Put) {
    if !p.take_out(&p.path("yazi/theme.toml"), |text| Ok(text.and_then(unpick))) {
        return;
    }
    let flavor = p.path("yazi/flavors/tonish.yazi");
    p.remove(&flavor.join("flavor.toml"));
    p.remove(&flavor.join("tmtheme.xml"));
    // Refused where something else is in it, which stays, as it isn't
    // tonish's; a failure to remove tonish's files is logged already.
    let _ = fs::remove_dir(&flavor);
}

/// `theme.toml` without tonish's flavour for the dark and the light, each
/// where it still picks it; none where neither does.
fn unpick(text: &str) -> Option<String> {
    let dark = edit::unset(text, Some("flavor"), "dark", "tonish");
    let light = edit::unset(
        dark.as_deref().unwrap_or(text),
        Some("flavor"),
        "light",
        "tonish",
    );
    light.or(dark)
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

    /// `take_back` from `home`, and whether it removed and edited.
    fn take_back_in(home: &Folder) -> (bool, bool) {
        let colours = colours("Nord");
        let mut p = Put::new("yazi", home.path(), &colours, "sans-serif");
        take_back(&mut p);
        (p.wrote, p.edited)
    }

    /// Each side goes only where it still picks tonish's, and the rest of
    /// `theme.toml` stays.
    #[test]
    fn yazi_switched_off_loses_both_flavours_and_the_folder() {
        let home = Folder::new("yazi-take-back");
        let theme = home.path().join("yazi/theme.toml");
        fs::create_dir_all(theme.parent().unwrap()).unwrap();
        let text = "[mgr]\ncwd = { fg = \"cyan\" }\n\n[flavor]\ndark = \"noctalia\"\nlight = \"noctalia\"\n";
        fs::write(&theme, text).unwrap();
        let colours = colours("Nord");
        put(&mut Put::new("yazi", home.path(), &colours, "sans-serif"));
        assert_eq!(take_back_in(&home), (true, true));
        let want = "[mgr]\ncwd = { fg = \"cyan\" }\n\n[flavor]\n";
        assert_eq!(fs::read_to_string(&theme).unwrap(), want);
        assert!(!home.path().join("yazi/flavors/tonish.yazi").exists());
        assert!(home.path().join("yazi/flavors").is_dir());
        assert_eq!(take_back_in(&home), (false, false), "once");
        let light = "[flavor]\ndark = \"tonish\"\nlight = \"nord\"\n";
        assert_eq!(
            unpick(light).as_deref(),
            Some("[flavor]\nlight = \"nord\"\n")
        );
        let dark = "[flavor]\ndark = \"nord\"\nlight = 'tonish'\n";
        assert_eq!(unpick(dark).as_deref(), Some("[flavor]\ndark = \"nord\"\n"));
        assert_eq!(unpick("[flavor]\ndark = \"nord\"\n"), None);
    }

    /// What else is in it isn't tonish's.
    #[test]
    fn a_folder_with_more_in_it_than_tonish_s_flavour_stays() {
        let home = Folder::new("yazi-take-back-more");
        fs::create_dir_all(home.path().join("yazi")).unwrap();
        let colours = colours("Nord");
        put(&mut Put::new("yazi", home.path(), &colours, "sans-serif"));
        let flavor = home.path().join("yazi/flavors/tonish.yazi");
        fs::write(flavor.join("preview.png"), "").unwrap();
        assert_eq!(take_back_in(&home), (true, true));
        let mut left: Vec<_> = (fs::read_dir(&flavor).unwrap())
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        left.sort();
        assert_eq!(left, ["preview.png"]);
    }
}
