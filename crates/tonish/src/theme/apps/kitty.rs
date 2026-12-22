//! kitty: its colours, and tonish's font where kitty can take it, in
//! `themes/tonish.conf`, which `kitty.conf` includes, read again by every
//! running kitty on SIGUSR1, the font too.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use tracing::{debug, warn};

use super::{Put, Target, edit};
use crate::sync::lock;
use crate::{fonts, xdg};

pub(super) const APP: Target = Target {
    name: "kitty",
    on: |a| a.kitty,
    folders: &["kitty"],
    put,
    take_back,
    reload: Some(|| super::signal("kitty", "-USR1")),
    reads_itself: None,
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
fn put_with(p: &mut Put, system: &[PathBuf]) {
    let template = template(p.family(), fonts::monospaced);
    if !p.file(&p.path("kitty/themes/tonish.conf"), &template) {
        return;
    }
    let conf = p.path("kitty/kitty.conf");
    // kitty reads the system's kitty.conf only while the user has none, so
    // one made here would hide it (Noctalia's kitty `apply.sh`, v5.7.0).
    let hidden = if conf.exists() {
        None
    } else {
        (system.iter())
            .map(|d| d.join("kitty/kitty.conf"))
            .find(|f| f.is_file())
    };
    note_system(&conf, hidden.as_deref());
    if hidden.is_none() {
        p.edit(&conf, |text| Ok(include(text)));
    }
}

/// SIGUSR1 then has kitty read a config without tonish's colours, and fall
/// back on its own.
fn take_back(p: &mut Put) {
    let conf = p.path("kitty/kitty.conf");
    let included = |l: &str| l.trim() == INCLUDE;
    if p.take_out(&conf, |text| {
        Ok(text.and_then(|t| edit::without(t, included)))
    }) {
        p.remove(&p.path("kitty/themes/tonish.conf"));
    }
}

/// tonish's theme for kitty, with tonish's font `family` where kitty takes
/// it, as `monospaced`, which asks fontconfig, says.
fn template(family: &str, monospaced: impl FnOnce(&str) -> Result<bool, String>) -> String {
    // The template trims the family, so only a control character inside
    // it reaches kitty's file.
    if family.trim().contains(char::is_control) {
        // kitty reads its config by lines, as Python's universal newlines
        // split them, at a `\r` alone too (kitty 0.51's `conf/utils.py`), so
        // a line's end in the name would start a setting of its own, and
        // fontconfig, which falls back on another font for a name it doesn't
        // know, may well find that one monospaced.
        debug!(family = %family, "kitty keeps its own font, as tonish's has a line's end in it");
        return TEMPLATE.to_owned();
    }
    // kitty takes only a monospaced font, and falls back on another for one
    // that isn't, rather than keeping the one kitty.conf names.
    match monospaced(family) {
        Ok(true) => format!("{TEMPLATE}{FONT}"),
        Ok(false) => {
            debug!(family = %family, "kitty keeps its own font, as tonish's isn't monospaced");
            TEMPLATE.to_owned()
        }
        Err(e) => {
            debug!(family = %family, "kitty keeps its own font: {e}");
            TEMPLATE.to_owned()
        }
    }
}

/// Warns that `system`, the system's kitty.conf, keeps tonish from making
/// the user's, `conf`, once while it does, as the colours change many times
/// meanwhile: none once it no longer does, so that it warns again where
/// that comes back.
fn note_system(conf: &Path, system: Option<&Path>) {
    static NOTED: Mutex<Option<PathBuf>> = Mutex::new(None);
    let first = first_notice(&mut lock(&NOTED), system);
    if let Some(system) = system.filter(|_| first) {
        warn!(
            app = APP.name,
            file = %conf.display(),
            "cannot point an app's config at tonish's colours: a kitty.conf made here would hide {}: include tonish's colours there",
            system.display()
        );
    }
}

/// Whether `now`, the system's kitty.conf that keeps tonish from making
/// the user's, is one other than `noted`, the one warned about last, which
/// it then becomes. None is never.
fn first_notice(noted: &mut Option<PathBuf>, now: Option<&Path>) -> bool {
    let first = now.is_some_and(|now| noted.as_deref() != Some(now));
    *noted = now.map(Path::to_owned);
    first
}

/// `kitty.conf` including tonish's colours: the include at its end, after
/// those of other colours, which it wins over, and without a theme that
/// `kitty +kitten themes` put in, which would win over it; made where it
/// is missing. None where it includes them already.
fn include(text: Option<&str>) -> Option<String> {
    let text = text.unwrap_or_default();
    if edit::has_line(text, INCLUDE) {
        return None;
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
    Some(edit::append(&kept, INCLUDE))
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

    /// The rest of `kitty.conf` stays byte for byte, a commented include
    /// of tonish's theme too.
    #[test]
    fn kitty_switched_off_loses_the_include_and_the_theme() {
        let text = "# kitty\r\n  font_family   Iosevka  \n#include themes/tonish.conf\n\tmap ctrl+c copy\n";
        let home = home("kitty-take-back", Some(text));
        put_in(&home, &[]);
        let take_back_in = || {
            let colours = colours("Nord");
            let mut p = Put::new("kitty", home.path(), &colours, "sans-serif");
            take_back(&mut p);
            (p.wrote, p.edited)
        };
        assert_eq!(take_back_in(), (true, true));
        assert_eq!(conf(&home), text);
        assert!(!home.path().join("kitty/themes/tonish.conf").exists());
        assert!(home.path().join("kitty/themes").is_dir());
        assert_eq!(take_back_in(), (false, false), "once");
    }

    /// After the colours, with bold and italic following it, as kitty.conf
    /// may name faces of another family for them, for a family fontconfig
    /// spaces as mono, and for monospace where it stands for such a family.
    /// A change of the family alone writes the file again.
    #[test]
    fn kitty_takes_tonish_s_font_where_it_is_monospaced() {
        if !fonts::fontconfig_runs() {
            return;
        }
        let Some(mono) = fonts::a_monospaced_family() else {
            return;
        };
        let generic = fonts::monospaced("monospace") == Ok(true);
        let families = [generic.then_some("monospace"), Some(mono.as_str())];
        let home = home("kitty-font", Some(""));
        for family in families.into_iter().flatten() {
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
    /// keep the one kitty.conf names: here the family the machine's
    /// fontconfig stands sans-serif for.
    #[test]
    fn kitty_keeps_its_own_font_for_one_that_is_not() {
        let sans = fonts::shows("sans-serif").unwrap_or_else(|_| "sans-serif".into());
        let home = home("kitty-font-proportional", Some(""));
        put_in_font(&home, &[], &sans);
        assert_eq!(font_lines(&home), Vec::<String>::new());
    }

    /// kitty would read what follows the line's end as a setting of its
    /// own, and fontconfig, which falls back on another font for a name it
    /// doesn't know, may well call that one monospaced, so it isn't asked.
    /// A line's end at either end of the name is trimmed off it.
    #[test]
    fn a_family_with_a_line_s_end_keeps_kitty_s_own_font() {
        let asked = |_: &str| -> Result<bool, String> { panic!("fontconfig asked") };
        for family in ["Mono\nfont_size 30", "Mono\r\nfont_size 30", "Mono\tMono"] {
            assert_eq!(template(family, asked), TEMPLATE, "{family:?}");
        }
        let trimmed = template(" Mono \n", |_| Ok(true));
        assert!(trimmed.ends_with(FONT), "{trimmed}");

        let home = home("kitty-font-line", Some(""));
        put_in_font(&home, &[], "DejaVu Sans Mono\nfont_size 30");
        assert_eq!(font_lines(&home), Vec::<String>::new());
        let theme = fs::read_to_string(home.path().join("kitty/themes/tonish.conf")).unwrap();
        assert!(!theme.contains("font_size"), "{theme}");
    }

    /// The colours change many times while it lasts.
    #[test]
    fn the_system_s_kitty_conf_is_noted_once_while_it_lasts() {
        let etc = Path::new("/etc/xdg/kitty/kitty.conf");
        let usr = Path::new("/usr/local/etc/xdg/kitty/kitty.conf");
        let mut noted = None;
        assert!(first_notice(&mut noted, Some(etc)), "a new one");
        assert!(!first_notice(&mut noted, Some(etc)), "the same again");
        assert!(first_notice(&mut noted, Some(usr)), "another");
        assert!(!first_notice(&mut noted, None), "none is never noted");
        assert!(
            first_notice(&mut noted, Some(usr)),
            "again once it came back"
        );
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

    /// The scheme's own, even where they are too faint as text on its
    /// surface, as skwd-wall's light yellow and cyan are: a terminal's
    /// palette is the scheme's, for the terminal's background.
    #[test]
    fn kitty_s_theme_sets_all_sixteen_terminal_colours() {
        let folder = Folder::new("kitty-sixteen");
        let colours = super::super::faint();
        let text = Put::new("kitty", folder.path(), &colours, "sans-serif").render(TEMPLATE);
        let text = text.unwrap();
        let setting = |key: &str| {
            let line = text
                .lines()
                .find(|l| l.split_whitespace().next() == Some(key));
            line.unwrap_or_else(|| panic!("no {key}"))
                .split_whitespace()
                .nth(1)
                .unwrap()
        };
        let ansi = crate::theme::schemes::ANSI;
        for (i, (bright, colour)) in ([false, true].iter())
            .flat_map(|b| ansi.map(|c| (*b, c)))
            .enumerate()
        {
            let side = if bright { "bright" } else { "normal" };
            let role = hex(&colours, &format!("terminal_{side}_{colour}"));
            assert_eq!(setting(&format!("color{i}")), role, "color{i}");
        }
        assert_eq!(setting("color3"), "#e1e0ff");
        assert_eq!(setting("color6"), "#f2e2ae");
    }
}
