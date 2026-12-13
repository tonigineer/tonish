//! kitty: its colours in `themes/tonish.conf`, which `kitty.conf` includes,
//! read again by every running kitty on SIGUSR1.

use std::path::PathBuf;

use super::{App, Put, edit};
use crate::xdg;

pub(super) const APP: App = App {
    name: "kitty",
    on: |a| a.kitty,
    folders: &["kitty"],
    put,
    reload: Some(|| super::signal("kitty", "-USR1")),
};

const TEMPLATE: &str = include_str!("../../../../../assets/app-colours/kitty/tonish.conf");

/// As kitty.conf names it, from its own folder.
const INCLUDE: &str = "include themes/tonish.conf";

fn put(p: &mut Put) {
    put_with(p, &xdg::config_dirs());
}

/// As [`put`], with `system` for the system's config folders.
pub(super) fn put_with(p: &mut Put, system: &[PathBuf]) {
    if !p.file(&p.path("kitty/themes/tonish.conf"), TEMPLATE) {
        return;
    }
    let system = (system.iter())
        .map(|d| d.join("kitty/kitty.conf"))
        .find(|f| f.is_file());
    p.edit(&p.path("kitty/kitty.conf"), |text| include(text, system));
}

/// `kitty.conf` including tonish's colours: the include at its end, after
/// those of other colours, which it wins over, and without a theme that
/// `kitty +kitten themes` put in, which would win over it. A kitty.conf the
/// user hasn't is made, unless the system has one, which kitty reads only
/// while the user has none (Noctalia's kitty `apply.sh`, v5.7.0).
fn include(text: Option<&str>, system: Option<PathBuf>) -> Result<Option<String>, String> {
    let text = match (text, system) {
        (Some(text), _) => text,
        (None, Some(system)) => {
            return Err(format!(
                "a kitty.conf made here would hide {}: include tonish's colours there",
                system.display()
            ));
        }
        (None, None) => "",
    };
    if edit::has_line(text, INCLUDE) {
        return Ok(None);
    }
    let mut kept = String::with_capacity(text.len());
    // The theme's lines, kept back until its end shows it is a block.
    let mut theme: Option<String> = None;
    for line in text.split_inclusive('\n') {
        match (line.trim_end(), &mut theme) {
            ("# BEGIN_KITTY_THEME", None) => theme = Some(line.to_owned()),
            ("# END_KITTY_THEME", Some(_)) => theme = None,
            (_, Some(block)) => block.push_str(line),
            (_, None) => kept.push_str(line),
        }
    }
    // A start without its end is no block kitty wrote, and what follows it
    // is the user's.
    kept.push_str(&theme.unwrap_or_default());
    Ok(Some(edit::append(&kept, INCLUDE)))
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::super::{colours, hex};
    use super::*;
    use crate::testing::Folder;

    /// A config home with `kitty.conf` holding `text`, or none.
    fn home(name: &str, text: Option<&str>) -> Folder {
        let home = Folder::new(name);
        fs::create_dir_all(home.path().join("kitty")).unwrap();
        if let Some(text) = text {
            fs::write(home.path().join("kitty/kitty.conf"), text).unwrap();
        }
        home
    }

    /// `put_with` into `home`, with `system` for the system's folders, and
    /// whether it wrote tonish's file and edited kitty.conf.
    fn put_in(home: &Folder, system: &[PathBuf]) -> (bool, bool) {
        let colours = colours("Nord");
        let mut p = Put::new("kitty", home.path(), &colours);
        put_with(&mut p, system);
        (p.wrote, p.edited)
    }

    fn conf(home: &Folder) -> String {
        fs::read_to_string(home.path().join("kitty/kitty.conf")).unwrap()
    }

    /// With the scheme's terminal background as kitty's.
    #[test]
    fn kitty_s_config_gets_the_include_once() {
        let home = home(
            "kitty-include",
            Some("font_size 11\ninclude noctalia.conf\n"),
        );
        assert_eq!(put_in(&home, &[]), (true, true));
        let want = "font_size 11\ninclude noctalia.conf\ninclude themes/tonish.conf\n";
        assert_eq!(conf(&home), want);
        let theme = fs::read_to_string(home.path().join("kitty/themes/tonish.conf")).unwrap();
        let background = format!(
            "background            {}",
            hex(&colours("Nord"), "terminal_background")
        );
        assert!(theme.lines().any(|l| l == background), "{theme}");
        assert_eq!(put_in(&home, &[]), (false, false), "once");
        assert_eq!(conf(&home), want);
    }

    /// The one `kitty +kitten themes` writes, which would win over tonish's.
    #[test]
    fn a_kitty_theme_block_is_removed() {
        let text = "font_size 11\n\n# BEGIN_KITTY_THEME\n# Nord\ninclude current-theme.conf\n\
            # END_KITTY_THEME\nshell fish\n";
        let home = home("kitty-theme-block", Some(text));
        put_in(&home, &[]);
        let want = "font_size 11\n\nshell fish\ninclude themes/tonish.conf\n";
        assert_eq!(conf(&home), want);
    }

    /// A theme's start without its end is no block kitty wrote, and the
    /// rest of the file is no theme of its.
    #[test]
    fn a_kitty_theme_block_without_its_end_is_kept() {
        let text = "# BEGIN_KITTY_THEME\ninclude current-theme.conf\nshell fish\n";
        let home = home("kitty-theme-unended", Some(text));
        put_in(&home, &[]);
        assert_eq!(conf(&home), format!("{text}include themes/tonish.conf\n"));
    }

    #[test]
    fn the_rest_of_kitty_conf_is_kept_byte_for_byte() {
        let text = "# kitty\r\n  font_family   Iosevka  \n\n\tmap ctrl+c copy\n#include themes/tonish.conf";
        let home = home("kitty-rest", Some(text));
        put_in(&home, &[]);
        assert_eq!(conf(&home), format!("{text}\ninclude themes/tonish.conf\n"));
    }

    /// kitty reads the system's only while the user has none, so tonish
    /// makes none, and says why. Without one there either, it makes the
    /// user's with the include alone.
    #[test]
    fn a_kitty_conf_in_xdg_config_dirs_is_not_hidden() {
        let home = home("kitty-system", None);
        let system = home.path().join("etc-xdg");
        fs::create_dir_all(system.join("kitty")).unwrap();
        fs::write(system.join("kitty/kitty.conf"), "font_size 14\n").unwrap();
        assert_eq!(put_in(&home, std::slice::from_ref(&system)), (true, false));
        assert!(!home.path().join("kitty/kitty.conf").exists());
        assert!(home.path().join("kitty/themes/tonish.conf").is_file());
        fs::remove_file(system.join("kitty/kitty.conf")).unwrap();
        assert_eq!(put_in(&home, &[system]), (false, true));
        assert_eq!(conf(&home), "include themes/tonish.conf\n");
    }
}
