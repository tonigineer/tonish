//! btop: its colours in `themes/tonish.theme`, which `btop.conf` picks,
//! read again by every running btop on SIGUSR2.

use super::{Put, Target, edit};

pub(super) const APP: Target = Target {
    name: "btop",
    on: |a| a.btop,
    folders: &["btop"],
    put,
    reload: Some(|| super::signal("btop", "-USR2")),
};

const TEMPLATE: &str = include_str!("../../../../../assets/app-colours/btop/tonish.theme");

fn put(p: &mut Put) {
    if p.file(&p.path("btop/themes/tonish.theme"), TEMPLATE) {
        p.edit(&p.path("btop/btop.conf"), |text| Ok(text.map(pick)));
    }
}

/// `btop.conf` picking tonish's theme, in place of another. One that is
/// missing is left so: btop writes its own, with every setting, as it
/// first quits.
fn pick(text: &str) -> String {
    edit::set(text, None, "color_theme", r#"color_theme = "tonish""#)
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::super::colours;
    use super::*;
    use crate::testing::Folder;

    #[test]
    fn btop_conf_selects_tonish_replacing_another_theme() {
        let home = Folder::new("btop-theme");
        let text = "#? Config file for btop\ncolor_theme = \"/home/me/.config/btop/themes/noctalia.theme\"\n\
            theme_background = False\nupdate_ms = 1000\n";
        fs::create_dir_all(home.path().join("btop")).unwrap();
        fs::write(home.path().join("btop/btop.conf"), text).unwrap();
        let colours = colours("Nord");
        let mut p = Put::new("btop", home.path(), &colours, "sans-serif");
        put(&mut p);
        assert!(p.wrote && p.edited);
        let want = "#? Config file for btop\ncolor_theme = \"tonish\"\n\
            theme_background = False\nupdate_ms = 1000\n";
        assert_eq!(
            fs::read_to_string(home.path().join("btop/btop.conf")).unwrap(),
            want
        );
        assert!(home.path().join("btop/themes/tonish.theme").is_file());
        // One btop hasn't written yet is left for it to write.
        fs::remove_file(home.path().join("btop/btop.conf")).unwrap();
        let mut p = Put::new("btop", home.path(), &colours, "sans-serif");
        put(&mut p);
        assert!(!p.edited && !home.path().join("btop/btop.conf").exists());
    }
}
