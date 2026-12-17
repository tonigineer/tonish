//! btop: its colours in `themes/tonish.theme`, which `btop.conf` picks,
//! read again by every running btop on SIGUSR2.

use super::{Put, Target, edit};

pub(super) const APP: Target = Target {
    name: "btop",
    on: |a| a.btop,
    folders: &["btop"],
    put,
    take_back,
    reload: Some(|| super::signal("btop", "-USR2")),
    reads_itself: None,
};

const TEMPLATE: &str = include_str!("../../../../../assets/app-colours/btop/tonish.theme");

fn put(p: &mut Put) {
    if p.file(&p.path("btop/themes/tonish.theme"), TEMPLATE) {
        p.edit(&p.path("btop/btop.conf"), |text| Ok(text.map(pick)));
    }
}

fn take_back(p: &mut Put) {
    let conf = p.path("btop/btop.conf");
    if p.take_out(&conf, |text| {
        Ok(text.and_then(|t| edit::unset(t, None, "color_theme", "tonish")))
    }) {
        p.remove(&p.path("btop/themes/tonish.theme"));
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

    /// The line goes, so that btop takes its default; one the user picked
    /// in place of tonish's since stays.
    #[test]
    fn btop_switched_off_loses_its_theme_but_keeps_one_of_the_user_s() {
        let home = Folder::new("btop-take-back");
        let conf = home.path().join("btop/btop.conf");
        fs::create_dir_all(conf.parent().unwrap()).unwrap();
        fs::write(
            &conf,
            "#? Config file for btop\ncolor_theme = \"Default\"\nupdate_ms = 1000\n",
        )
        .unwrap();
        let colours = colours("Nord");
        put(&mut Put::new("btop", home.path(), &colours, "sans-serif"));
        let take_back_in = || {
            let mut p = Put::new("btop", home.path(), &colours, "sans-serif");
            take_back(&mut p);
            (p.wrote, p.edited)
        };
        assert_eq!(take_back_in(), (true, true));
        let want = "#? Config file for btop\nupdate_ms = 1000\n";
        assert_eq!(fs::read_to_string(&conf).unwrap(), want);
        assert!(!home.path().join("btop/themes/tonish.theme").exists());
        let theirs = "color_theme = \"nord\"\nupdate_ms = 1000\n";
        fs::write(&conf, theirs).unwrap();
        assert_eq!(take_back_in(), (false, false));
        assert_eq!(fs::read_to_string(&conf).unwrap(), theirs);
    }

    /// Every key of btop 1.4.8's default theme (`Default_theme` in
    /// `src/btop_theme.cpp`), which btop takes for a key a theme leaves out,
    /// once each, and no other.
    #[test]
    fn btop_s_theme_sets_every_key_btop_s_default_has() {
        let default = [
            "main_bg",
            "main_fg",
            "title",
            "hi_fg",
            "selected_bg",
            "selected_fg",
            "inactive_fg",
            "graph_text",
            "meter_bg",
            "proc_misc",
            "cpu_box",
            "mem_box",
            "net_box",
            "proc_box",
            "div_line",
            "temp_start",
            "temp_mid",
            "temp_end",
            "cpu_start",
            "cpu_mid",
            "cpu_end",
            "free_start",
            "free_mid",
            "free_end",
            "cached_start",
            "cached_mid",
            "cached_end",
            "available_start",
            "available_mid",
            "available_end",
            "used_start",
            "used_mid",
            "used_end",
            "download_start",
            "download_mid",
            "download_end",
            "upload_start",
            "upload_mid",
            "upload_end",
            "process_start",
            "process_mid",
            "process_end",
            "proc_pause_bg",
            "proc_follow_bg",
            "proc_banner_bg",
            "proc_banner_fg",
            "followed_bg",
            "followed_fg",
        ];
        let mut set: Vec<_> = (TEMPLATE.lines())
            .filter_map(|l| l.strip_prefix("theme[")?.split_once(']'))
            .map(|(key, _)| key)
            .collect();
        let mut want = default.to_vec();
        set.sort_unstable();
        want.sort_unstable();
        assert_eq!(set, want);
    }
}
