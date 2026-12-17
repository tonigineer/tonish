//! Hyprland: the colours of its borders, its groups, its background and its
//! shadow in `tonish.lua`, which a Lua config requires, or in
//! `tonish.conf`, which a classic config sources. Hyprland reads the file
//! again by itself as it changes, where it read it before and
//! `misc:disable_autoreload` isn't set, and otherwise after a reload over
//! its socket.

use std::fs;
use std::path::{Path, PathBuf};

use tracing::debug;

use super::{Put, Target, edit};
use crate::xdg;

pub(super) const APP: Target = Target {
    name: "hyprland",
    on: |a| a.hyprland,
    folders: &["hypr"],
    put,
    take_back,
    reload: Some(crate::hyprland::reload),
    reads_itself: Some(crate::hyprland::autoreloads),
};

const LUA: &str = include_str!("../../../../../assets/app-colours/hyprland/tonish.lua");
const CLASSIC: &str = include_str!("../../../../../assets/app-colours/hyprland/tonish.conf");

/// What a Lua config gets where none of its files requires tonish's yet.
const REQUIRE: &str = "-- The borders' and the groups' colours, which tonish writes.\nrequire(\"tonish\").apply_theme()";

fn put(p: &mut Put) {
    let hypr = p.path("hypr");
    // A Hyprland that has both reads the Lua config, as Noctalia's
    // `apply.sh` (v5.7.0) takes it.
    if hypr.join("hyprland.lua").is_file() {
        if !p.file(&hypr.join("tonish.lua"), LUA) || requires_tonish(&hypr) {
            return;
        }
        p.edit(&hypr.join("hyprland.lua"), |text| {
            Ok(text.map(|text| edit::append(text, REQUIRE)))
        });
    } else if p.file(&hypr.join("tonish.conf"), CLASSIC) {
        let line = format!("source = {}", sourced(&hypr.join("tonish.conf")));
        p.edit(&hypr.join("hyprland.conf"), |text| {
            Ok(text
                .filter(|t| !sources_tonish(t))
                .map(|t| edit::append(t, &line)))
        });
    }
}

/// Both forms are taken back, whichever Hyprland reads, so that a config
/// that moved from one to the other loses the first's too.
fn take_back(p: &mut Put) {
    let hypr = p.path("hypr");
    let required = |l: &str| REQUIRE.lines().any(|r| l.trim() == r);
    if p.take_out(&hypr.join("hyprland.lua"), |text| {
        Ok(text.and_then(|t| edit::without(t, required)))
    }) && hypr.join("tonish.lua").is_file()
    {
        // Hyprland would stop at a `require` of a module that isn't there,
        // where one in `pcall` falls back.
        match requires_bare(&hypr) {
            Some(file) => {
                debug!(file = %file.display(), "tonish.lua kept, as a Lua file requires it")
            }
            None => p.remove(&hypr.join("tonish.lua")),
        }
    }
    if p.take_out(&hypr.join("hyprland.conf"), |text| {
        Ok(text.and_then(|t| edit::without(t, sources)))
    }) {
        p.remove(&hypr.join("tonish.conf"));
    }
}

/// Whether a Lua file of the config's, in `hypr` or a folder in it,
/// requires tonish's module already, in whatever form: the user's own may
/// take its palette alone, as `require("tonish").palette`, or through
/// `pcall(require, "tonish")`, and then wants no `apply_theme()`.
fn requires_tonish(hypr: &Path) -> bool {
    (config_lua(hypr).iter())
        .any(|f| (fs::read_to_string(f).unwrap_or_default().lines()).any(requires))
}

/// The first Lua file of the config's that requires tonish's module outside
/// `pcall`, as [`requires_tonish`] finds them. A line that holds `pcall`
/// counts as in it, and one that only names tonish's module in a comment
/// counts as a `require`, so that tonish's module is kept rather than lost
/// where the line is in doubt.
fn requires_bare(hypr: &Path) -> Option<PathBuf> {
    (config_lua(hypr).into_iter()).find(|f| {
        (fs::read_to_string(f).unwrap_or_default().lines())
            .any(|l| requires(l) && !l.contains("pcall"))
    })
}

/// Whether `line`, of a Lua file, requires tonish's module.
fn requires(line: &str) -> bool {
    line.contains("require") && (line.contains("\"tonish\"") || line.contains("'tonish'"))
}

/// The Lua files of the config's, in `hypr` and the folders in it, but
/// tonish's own module, which names itself in its comments.
fn config_lua(hypr: &Path) -> Vec<PathBuf> {
    let mut files = lua_files(hypr);
    for folder in (fs::read_dir(hypr).into_iter().flatten().flatten())
        .map(|e| e.path())
        .filter(|p| p.is_dir())
    {
        files.extend(lua_files(&folder));
    }
    let own = hypr.join("tonish.lua");
    files.retain(|f| *f != own);
    files
}

fn lua_files(folder: &Path) -> Vec<PathBuf> {
    (fs::read_dir(folder).into_iter().flatten().flatten())
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "lua") && p.is_file())
        .collect()
}

/// Whether a line of a classic config sources tonish's colours.
fn sources_tonish(text: &str) -> bool {
    text.lines().any(sources)
}

/// Whether `line`, of a classic config, sources tonish's colours.
fn sources(line: &str) -> bool {
    (line.trim().split_once('='))
        .is_some_and(|(k, v)| k.trim() == "source" && v.contains("tonish.conf"))
}

/// `file` as a classic config sources it: from `~` where it is in the home
/// folder, which Hyprland expands, so that the line holds wherever the
/// home folder is.
fn sourced(file: &Path) -> String {
    match xdg::home().and_then(|h| file.strip_prefix(h).ok().map(Path::to_owned)) {
        Some(rest) => format!("~/{}", rest.display()),
        None => file.display().to_string(),
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::super::{colours, hex};
    use super::*;
    use crate::testing::Folder;

    /// A config home with `files` in `hypr`, by their paths there.
    fn home(name: &str, files: &[(&str, &str)]) -> Folder {
        let home = Folder::new(name);
        for (file, text) in files {
            let path = home.path().join("hypr").join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }
        home
    }

    fn put_in(home: &Folder) -> (bool, bool) {
        let colours = colours("Nord");
        let mut p = Put::new("hyprland", home.path(), &colours, "sans-serif");
        put(&mut p);
        (p.wrote, p.edited)
    }

    fn read(home: &Folder, file: &str) -> String {
        fs::read_to_string(home.path().join("hypr").join(file)).unwrap()
    }

    /// The user's `conf/colors.lua` takes the palette alone, through a
    /// `pcall`, and paints the borders itself.
    #[test]
    fn a_lua_config_that_requires_tonish_gets_no_line() {
        let main = "require(\"conf.colors\")\nrequire(\"conf.vanity\")\n";
        let colors = "local ok, tonish = pcall(require, \"tonish\")\n";
        let home = home(
            "hypr-required",
            &[("hyprland.lua", main), ("conf/colors.lua", colors)],
        );
        assert_eq!(put_in(&home), (true, false));
        assert_eq!(read(&home, "hyprland.lua"), main);
        assert!(home.path().join("hypr/tonish.lua").is_file());
        assert!(!home.path().join("hypr/tonish.conf").exists());
    }

    #[test]
    fn a_lua_config_without_it_gets_apply_theme_appended() {
        let main = "require(\"conf.vanity\")";
        let home = home("hypr-lua", &[("hyprland.lua", main), ("hyprland.conf", "")]);
        assert_eq!(put_in(&home), (true, true));
        assert_eq!(put_in(&home), (false, false), "once");
        assert_eq!(read(&home, "hyprland.lua"), format!("{main}\n{REQUIRE}\n"));
        assert_eq!(read(&home, "hyprland.conf"), "", "a Lua config's alone");
    }

    #[test]
    fn a_classic_config_sources_tonish_conf_once() {
        let main = "source = ~/.config/hypr/noctalia.conf\n";
        let home = home("hypr-classic", &[("hyprland.conf", main)]);
        assert_eq!(put_in(&home), (true, true));
        assert_eq!(put_in(&home), (false, false), "once");
        let conf = read(&home, "hyprland.conf");
        let added = conf.strip_prefix(main).unwrap();
        let line = format!(
            "source = {}\n",
            sourced(&home.path().join("hypr/tonish.conf"))
        );
        assert_eq!(added, line);
        assert!(added.ends_with("hypr/tonish.conf\n"), "{added}");
        let classic = read(&home, "tonish.conf");
        let primary = &hex(&colours("Nord"), "primary")[1..];
        assert!(
            classic.contains(&format!("$primary = rgb({primary})")),
            "{classic}"
        );
        assert!(!home.path().join("hypr/tonish.lua").exists());
    }

    /// For the user's own config to set what follows light and dark, such
    /// as GTK's preference, from the side tonish shows.
    #[test]
    fn hyprland_s_module_returns_the_side_shown_as_mode() {
        let home = home("hypr-mode", &[("hyprland.lua", "")]);
        for (shows_light, mode) in [(false, "dark"), (true, "light")] {
            let colours = super::super::Colours {
                shows_light,
                ..colours("Nord")
            };
            let mut p = Put::new("hyprland", home.path(), &colours, "sans-serif");
            put(&mut p);
            let lua = read(&home, "tonish.lua");
            let returned = lua.rsplit_once("return {").unwrap().1;
            let line = format!("mode = \"{mode}\",");
            assert!(returned.lines().any(|l| l.trim() == line), "{returned}");
        }
    }

    /// Every role, by its name, as bare hex, for the user's own config to
    /// take.
    #[test]
    fn the_palette_names_every_role_in_bare_hex() {
        let c = colours("Nord");
        let home = home("hypr-palette", &[("hyprland.lua", "")]);
        put_in(&home);
        let lua = read(&home, "tonish.lua");
        let table = (lua.split_once("local palette = {\n").unwrap().1)
            .split_once("\n}")
            .unwrap()
            .0;
        let palette: BTreeMap<&str, &str> = (table.lines())
            .map(|l| {
                let (name, value) = l.split_once('=').unwrap();
                (
                    name.trim(),
                    value.trim().trim_end_matches(',').trim_matches('"'),
                )
            })
            .collect();
        let names: Vec<_> = palette.keys().copied().collect();
        assert_eq!(names, c.dark.names().collect::<Vec<_>>());
        for (name, value) in palette {
            assert_eq!(value, &hex(&c, name)[1..], "{name}");
        }
    }

    /// `take_back` from `home`, and whether it removed and edited.
    fn take_back_in(home: &Folder) -> (bool, bool) {
        let colours = colours("Nord");
        let mut p = Put::new("hyprland", home.path(), &colours, "sans-serif");
        take_back(&mut p);
        (p.wrote, p.edited)
    }

    /// Both of the lines tonish appended go, and the rest of
    /// `hyprland.lua` stays byte for byte.
    #[test]
    fn hyprland_lua_switched_off_loses_the_require_and_tonish_lua() {
        let main = "require(\"conf.vanity\")\n";
        let home = home("hypr-take-back-lua", &[("hyprland.lua", main)]);
        put_in(&home);
        assert_eq!(take_back_in(&home), (true, true));
        assert_eq!(read(&home, "hyprland.lua"), main);
        assert!(!home.path().join("hypr/tonish.lua").exists());
        assert_eq!(take_back_in(&home), (false, false), "once");
    }

    /// Hyprland would stop at that `require` without tonish's module,
    /// where one in a `pcall`, as the user's own `conf/colors.lua` has it,
    /// falls back.
    #[test]
    fn tonish_lua_stays_where_a_lua_file_requires_it_without_pcall() {
        let main = "require(\"conf.colors\")\n";
        let bare = "local palette = require(\"tonish\").palette\n";
        let home = home(
            "hypr-take-back-required",
            &[("hyprland.lua", main), ("conf/colors.lua", bare)],
        );
        put_in(&home);
        assert_eq!(take_back_in(&home), (false, false));
        assert!(home.path().join("hypr/tonish.lua").is_file());
        let colors = home.path().join("hypr/conf/colors.lua");
        assert_eq!(
            requires_bare(&home.path().join("hypr")),
            Some(colors.clone())
        );
        fs::write(&colors, "local ok, tonish = pcall(require, \"tonish\")\n").unwrap();
        assert_eq!(take_back_in(&home), (true, false));
        assert!(!home.path().join("hypr/tonish.lua").exists());
        assert_eq!(read(&home, "hyprland.lua"), main);
    }

    #[test]
    fn a_classic_hyprland_switched_off_loses_the_source_line_and_tonish_conf() {
        let main = "source = ~/.config/hypr/noctalia.conf\n";
        let home = home("hypr-take-back-classic", &[("hyprland.conf", main)]);
        put_in(&home);
        assert_eq!(take_back_in(&home), (true, true));
        assert_eq!(read(&home, "hyprland.conf"), main);
        assert!(!home.path().join("hypr/tonish.conf").exists());
    }
}
