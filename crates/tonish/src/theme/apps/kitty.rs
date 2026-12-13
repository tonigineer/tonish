//! kitty: its colours, and tonish's font where kitty can take it, in
//! `themes/tonish.conf`, which `kitty.conf` includes, read again by every
//! running kitty on SIGUSR1, the font too.

use std::path::PathBuf;

use tracing::debug;

use super::{App, Put, edit};
use crate::{fonts, xdg};

pub(super) const APP: App = App {
    name: "kitty",
    on: |a| a.kitty,
    folders: &["kitty"],
    put,
    reload: Some(|| super::signal("kitty", "-USR1")),
};

const TEMPLATE: &str = include_str!("../../../../../assets/app-colours/kitty/tonish.conf");

/// tonish's font, after the colours. Bold and italic follow it, since
/// kitty.conf may name faces of another family for them, which would stay
/// beside it.
const FONT: &str = "
font_family      {{font.family}}
bold_font        auto
italic_font      auto
bold_italic_font auto
";

/// As kitty.conf names it, from its own folder.
const INCLUDE: &str = "include themes/tonish.conf";

fn put(p: &mut Put) {
    put_with(p, &xdg::config_dirs());
}

/// As [`put`], with `system` for the system's config folders.
pub(super) fn put_with(p: &mut Put, system: &[PathBuf]) {
    // kitty takes only a monospaced font, and falls back on another for one
    // that isn't, rather than keeping the one kitty.conf names.
    let family = p.family();
    let template = match fonts::monospaced(family) {
        Ok(true) => format!("{TEMPLATE}{FONT}"),
        Ok(false) => {
            debug!(family = %family, "kitty keeps its own font, as tonish's isn't monospaced");
            TEMPLATE.to_owned()
        }
        Err(e) => {
            debug!(family = %family, "kitty keeps its own font: {e}");
            TEMPLATE.to_owned()
        }
    };
    if !p.file(&p.path("kitty/themes/tonish.conf"), &template) {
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
        put_in_font(home, system, "sans-serif")
    }

    /// As [`put_in`], with tonish's font `family`.
    fn put_in_font(home: &Folder, system: &[PathBuf], family: &str) -> (bool, bool) {
        let colours = colours("Nord");
        let mut p = Put::new("kitty", home.path(), &colours, family);
        put_with(&mut p, system);
        (p.wrote, p.edited)
    }

    /// The lines of tonish's file that set a font, as kitty.conf's keys.
    fn font_lines(home: &Folder) -> Vec<String> {
        let theme = fs::read_to_string(home.path().join("kitty/themes/tonish.conf")).unwrap();
        (theme.lines())
            .filter(|l| l.contains("_font") || l.starts_with("font_family"))
            .map(|l| l.split_whitespace().collect::<Vec<_>>().join(" "))
            .collect()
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

    /// After the colours, with bold and italic following it, as kitty.conf
    /// may name faces of another family for them. A change of the family
    /// alone writes the file again.
    #[test]
    fn kitty_takes_tonish_s_font_where_it_is_monospaced() {
        if !fonts::fontconfig_runs() {
            return;
        }
        let home = home("kitty-font", Some(""));
        for family in ["monospace", "DejaVu Sans Mono"] {
            assert!(put_in_font(&home, &[], family).0, "{family}");
            let want = [
                format!("font_family {family}"),
                "bold_font auto".into(),
                "italic_font auto".into(),
                "bold_italic_font auto".into(),
            ];
            assert_eq!(font_lines(&home), want);
        }
    }

    /// kitty would fall back on a monospaced font of its own rather than
    /// keep the one kitty.conf names.
    #[test]
    fn kitty_keeps_its_own_font_for_one_that_is_not() {
        let home = home("kitty-font-proportional", Some(""));
        put_in_font(&home, &[], "DejaVu Sans");
        assert_eq!(font_lines(&home), Vec::<String>::new());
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
