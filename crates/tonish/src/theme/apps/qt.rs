//! Qt, through qt5ct and qt6ct: their colours in `colors/tonish.conf`,
//! which each one's config picks. Qt apps read it as they start.

use super::{Put, Target, edit};

pub(super) const APP: Target = Target {
    name: "qt",
    on: |a| a.qt,
    folders: &["qt5ct", "qt6ct"],
    put,
    reload: None,
};

const TEMPLATE: &str = include_str!("../../../../../assets/app-colours/qt/tonish.conf");

fn put(p: &mut Put) {
    for tool in ["qt5ct", "qt6ct"] {
        if !p.path(tool).is_dir() {
            continue;
        }
        let colours = p.path(&format!("{tool}/colors/tonish.conf"));
        if !p.file(&colours, TEMPLATE) {
            continue;
        }
        let path = colours.display().to_string();
        p.edit(&p.path(&format!("{tool}/{tool}.conf")), |text| {
            Ok(text.map(|text| pick(text, &path)))
        });
    }
}

/// The config of qt5ct or qt6ct with tonish's colours, at `path`, picked as
/// its own palette. A config that is missing is left so: qt5ct writes its
/// own as it first saves, with the rest of what it sets.
fn pick(text: &str, path: &str) -> String {
    let text = edit::set(
        text,
        Some("Appearance"),
        "color_scheme_path",
        &format!("color_scheme_path={path}"),
    );
    edit::set(
        &text,
        Some("Appearance"),
        "custom_palette",
        "custom_palette=true",
    )
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::super::colours;
    use super::*;
    use crate::testing::Folder;

    fn put_in(home: &Folder) -> (bool, bool) {
        let colours = colours("Nord");
        let mut p = Put::new("qt", home.path(), &colours, "sans-serif");
        put(&mut p);
        (p.wrote, p.edited)
    }

    /// In place of another scheme, the rest of the file as it was.
    #[test]
    fn qtct_points_at_tonish_s_colours() {
        let home = Folder::new("qtct-points");
        let text = "[Appearance]\ncolor_scheme_path=/home/me/.config/qt6ct/colors/noctalia.conf\n\
            custom_palette=false\nicon_theme=Papirus-Dark\n\n[Fonts]\nfixed=\"Iosevka,12\"\n";
        fs::create_dir_all(home.path().join("qt6ct")).unwrap();
        fs::write(home.path().join("qt6ct/qt6ct.conf"), text).unwrap();
        assert_eq!(put_in(&home), (true, true));
        assert_eq!(put_in(&home), (false, false), "once");
        let colours = home.path().join("qt6ct/colors/tonish.conf");
        assert!(colours.is_file());
        let want = format!(
            "[Appearance]\ncolor_scheme_path={}\ncustom_palette=true\n\
             icon_theme=Papirus-Dark\n\n[Fonts]\nfixed=\"Iosevka,12\"\n",
            colours.display()
        );
        assert_eq!(
            fs::read_to_string(home.path().join("qt6ct/qt6ct.conf")).unwrap(),
            want
        );
        assert!(!home.path().join("qt5ct").exists());
    }

    /// qt6ct writes its own as it first saves, with everything it sets.
    #[test]
    fn a_missing_qtct_conf_is_not_created() {
        let home = Folder::new("qtct-missing");
        fs::create_dir_all(home.path().join("qt6ct")).unwrap();
        assert_eq!(put_in(&home), (true, false));
        assert!(home.path().join("qt6ct/colors/tonish.conf").is_file());
        assert!(!home.path().join("qt6ct/qt6ct.conf").exists());
    }
}
