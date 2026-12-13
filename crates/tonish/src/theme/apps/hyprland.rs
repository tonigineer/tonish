//! Hyprland: its borders' and groups' colours in `tonish.lua`, which a Lua
//! config requires, or in `tonish.conf`, which a classic config sources,
//! and a reload over its socket, after which it reads them.

use std::fs;
use std::path::{Path, PathBuf};

use super::{Put, Target, edit};
use crate::xdg;

pub(super) const APP: Target = Target {
    name: "hyprland",
    on: |a| a.hyprland,
    folders: &["hypr"],
    put,
    reload: Some(crate::hyprland::reload),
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

/// Whether a Lua file of the config's, in `hypr` or a folder in it,
/// requires tonish's module already, in whatever form: the user's own may
/// take its palette alone, as `require("tonish").palette`, or through
/// `pcall(require, "tonish")`, and then wants no `apply_theme()`.
fn requires_tonish(hypr: &Path) -> bool {
    let mut files = lua_files(hypr);
    for folder in (fs::read_dir(hypr).into_iter().flatten().flatten())
        .map(|e| e.path())
        .filter(|p| p.is_dir())
    {
        files.extend(lua_files(&folder));
    }
    // Its own module names itself in its comments.
    let own = hypr.join("tonish.lua");
    (files.iter().filter(|f| **f != own)).any(|f| {
        (fs::read_to_string(f).unwrap_or_default().lines())
            .any(|l| l.contains("require") && (l.contains("\"tonish\"") || l.contains("'tonish'")))
    })
}

fn lua_files(folder: &Path) -> Vec<PathBuf> {
    (fs::read_dir(folder).into_iter().flatten().flatten())
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "lua") && p.is_file())
        .collect()
}

/// Whether a line of a classic config sources tonish's colours.
fn sources_tonish(text: &str) -> bool {
    text.lines().any(|l| {
        (l.trim().split_once('='))
            .is_some_and(|(k, v)| k.trim() == "source" && v.contains("tonish.conf"))
    })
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
}
