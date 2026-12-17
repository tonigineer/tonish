//! Zen: its colours in two stylesheets of tonish's in each profile's
//! `chrome` folder, `tonish-userChrome.css` for Zen's own interface and
//! `tonish-userContent.css` for its pages, such as a new tab, which
//! `userChrome.css` and `userContent.css` import first. Zen reads them as
//! it starts, so a new scheme shows once it has started again.
//!
//! Each stylesheet holds both sides of the scheme, under
//! `prefers-color-scheme`, which follows the desktop's light or dark
//! preference at once, and so tonish's side, which GTK's switch,
//! `theme.apps.gtk`, sets there. It does so only while Zen's theme is its
//! default, "System theme — auto": any other theme holds Zen and the
//! websites on the theme's own side (`browser.theme.toolbar-theme` and
//! `content-theme`, which `LightweightThemeConsumer.sys.mjs` sets from the
//! theme, in Zen 1.26b).
//!
//! The stylesheets are kept in the profile, beside the files that import
//! them, rather than in a cache, as Noctalia kept its: a cleared cache
//! would leave Zen without them until tonish's next write. Of a profile,
//! only `prefs.js`, `user.js` and the stylesheets are read, and nothing of
//! what the user browsed.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use tracing::info;

use super::{Put, Target, edit};
use crate::sync::lock;

pub(super) const APP: Target = Target {
    name: "zen",
    on: |a| a.zen,
    folders: &["~/.zen", "zen"],
    put,
    take_back,
    reload: None,
    reads_itself: None,
};

const USER_CHROME: &str = include_str!("../../../../../assets/app-colours/zen/userChrome.css");
const USER_CONTENT: &str = include_str!("../../../../../assets/app-colours/zen/userContent.css");

/// The preference without which Zen reads neither `userChrome.css` nor
/// `userContent.css`.
const STYLESHEETS: &str = "toolkit.legacyUserProfileCustomizations.stylesheets";

/// The preference that names the theme, and the default theme's id, "System
/// theme — auto", the one that follows the desktop's light or dark.
const THEME: &str = "extensions.activeThemeID";
const SYSTEM_THEME: &str = "default-theme@mozilla.org";

fn put(p: &mut Put) {
    let roots = p.folders(APP.folders);
    put_with(p, &roots);
}

/// As [`put`], with `roots` for the folders that hold Zen's profiles.
fn put_with(p: &mut Put, roots: &[PathBuf]) {
    for profile in roots.iter().flat_map(|root| profiles(root)) {
        let prefs = fs::read_to_string(profile.join("prefs.js")).unwrap_or_default();
        note_theme(&profile, theme(&prefs));
        let chrome = profile.join("chrome");
        let ui = p.file(&chrome.join("tonish-userChrome.css"), USER_CHROME);
        let pages = p.file(&chrome.join("tonish-userContent.css"), USER_CONTENT);
        if ui {
            p.edit(&chrome.join("userChrome.css"), |text| {
                Ok(import(text, "tonish-userChrome.css", "zen-userChrome.css"))
            });
        }
        if pages {
            p.edit(&chrome.join("userContent.css"), |text| {
                Ok(import(
                    text,
                    "tonish-userContent.css",
                    "zen-userContent.css",
                ))
            });
        }
        if ui || pages {
            p.edit(&profile.join("user.js"), |text| {
                Ok(stylesheets(text, &prefs))
            });
        }
    }
}

fn take_back(p: &mut Put) {
    let roots = p.folders(APP.folders);
    take_back_with(p, &roots);
}

/// As [`take_back`], with `roots` for the folders that hold Zen's profiles.
/// `user.js` keeps [`STYLESHEETS`], which any other stylesheet of the
/// user's needs too.
fn take_back_with(p: &mut Put, roots: &[PathBuf]) {
    for profile in roots.iter().flat_map(|root| profiles(root)) {
        let chrome = profile.join("chrome");
        for (file, theirs) in [
            ("tonish-userChrome.css", "userChrome.css"),
            ("tonish-userContent.css", "userContent.css"),
        ] {
            let line = import_line(file);
            if p.take_out(&chrome.join(theirs), |text| {
                Ok(text.and_then(|t| edit::without(t, |l| l.trim() == line)))
            }) {
                p.remove(&chrome.join(file));
            }
        }
    }
}

/// The theme `prefs_js` names, by its id; the system theme where it names
/// none.
fn theme(prefs_js: &str) -> &str {
    (prefs_js.lines().rev())
        .find_map(names_theme)
        .unwrap_or(SYSTEM_THEME)
}

/// The theme `line` names, as `user_pref("extensions.activeThemeID",
/// "…");` does; none for a line that sets anything else.
fn names_theme(line: &str) -> Option<&str> {
    let rest = line.trim().strip_prefix("user_pref(")?.trim_start();
    let rest = rest.strip_prefix(&format!("\"{THEME}\""))?.trim_start();
    let value = rest.strip_prefix(',')?.trim().strip_suffix(");")?.trim();
    value.strip_prefix('"')?.strip_suffix('"')
}

/// Logs that `profile`'s `theme` holds Zen on its own side, where it isn't
/// the system theme, once for each change of it, as the theme stays while
/// the colours change many times.
fn note_theme(profile: &Path, theme: &str) {
    static SEEN: Mutex<BTreeMap<PathBuf, String>> = Mutex::new(BTreeMap::new());
    let before = lock(&SEEN).insert(profile.to_owned(), theme.to_owned());
    if theme != SYSTEM_THEME && before.as_deref() != Some(theme) {
        info!(
            profile = %profile.display(),
            theme = %theme,
            "Zen's theme keeps Zen and its websites on its own side until it is System theme — auto"
        );
    }
}

/// The profiles that `profiles.ini` in `root` lists, each `[Profile…]`'s
/// `Path`, from `root` where its `IsRelative` is 1, as Firefox reads it.
/// Only those that hold a `prefs.js` count, as a profile Zen has started
/// in does, and none where `profiles.ini` is missing.
fn profiles(root: &Path) -> Vec<PathBuf> {
    let Ok(text) = fs::read_to_string(root.join("profiles.ini")) else {
        return Vec::new();
    };
    // Each profile's section's Path and whether it is relative.
    let mut listed: Vec<(Option<&str>, bool)> = Vec::new();
    let mut in_profile = false;
    for line in text.lines() {
        if let Some(name) = edit::heading(line) {
            in_profile = name.starts_with("Profile");
            if in_profile {
                listed.push((None, false));
            }
            continue;
        }
        let (Some((path, relative)), Some((key, value))) = (
            listed.last_mut().filter(|_| in_profile),
            line.split_once('='),
        ) else {
            continue;
        };
        match key.trim() {
            "Path" => *path = Some(value.trim()),
            "IsRelative" => *relative = value.trim() == "1",
            _ => {}
        }
    }
    (listed.into_iter())
        .filter_map(|(path, relative)| {
            let path = path?;
            Some(if relative {
                root.join(path)
            } else {
                PathBuf::from(path)
            })
        })
        .filter(|profile| profile.join("prefs.js").is_file())
        .collect()
}

/// `userChrome.css` or `userContent.css` importing tonish's stylesheet
/// `file` on its first line, in place of Noctalia's `noctalia`, which would
/// win over it as a later import, and which nothing keeps in step with the
/// scheme once tonish colours Zen. Every other line stays, in its order,
/// after tonish's import, so that the user's own imports still win over it.
/// A missing file is made with the import alone; none where nothing
/// changes.
fn import(text: Option<&str>, file: &str, noctalia: &str) -> Option<String> {
    let line = import_line(file);
    let noctalia = format!("noctalia/zen-browser/{noctalia}");
    let text = text.unwrap_or_default();
    let mut out = format!("{line}\n");
    for each in text.split_inclusive('\n') {
        let bare = each.trim();
        let theirs = bare.starts_with("@import") && bare.contains(&noctalia);
        if bare != line && !theirs {
            out.push_str(each);
        }
    }
    (out != text).then_some(out)
}

/// The line of `userChrome.css` or `userContent.css` that imports tonish's
/// stylesheet `file`.
fn import_line(file: &str) -> String {
    format!("@import \"{file}\";")
}

/// `user.js` setting [`STYLESHEETS`] true at its end, unless that is what
/// it sets already or, where it sets nothing of it, what `prefs_js` sets:
/// Zen takes `user.js` over `prefs.js` as it starts. A missing `user.js` is
/// made; none where nothing changes.
fn stylesheets(user_js: Option<&str>, prefs_js: &str) -> Option<String> {
    let user_js = user_js.unwrap_or_default();
    let last = |text: &str| text.lines().rev().find_map(sets);
    let on = last(user_js).or_else(|| last(prefs_js)) == Some(true);
    let line = format!("user_pref(\"{STYLESHEETS}\", true);");
    (!on).then(|| edit::append(user_js, &line))
}

/// What `line` sets [`STYLESHEETS`] to, as `user_pref("…", true);` does;
/// none for a line that sets anything else.
fn sets(line: &str) -> Option<bool> {
    let bare = line
        .split_whitespace()
        .collect::<String>()
        .replace('\'', "\"");
    let value =
        (bare.strip_prefix(&format!("user_pref(\"{STYLESHEETS}\",")))?.strip_suffix(");")?;
    match value {
        "true" => Some(true),
        "false" => Some(false),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Colours, colours};
    use super::*;
    use crate::testing::Folder;

    /// As Zen 1.26b writes it, with a profile Zen has started in and one it
    /// hasn't, and its install's section after them.
    const PROFILES: &str = "[Profile1]\nName=Default Profile\nIsRelative=1\n\
        Path=n8w6m2wj.Default Profile\nDefault=1\n\n[Profile0]\nName=Default (release)\n\
        IsRelative=1\nPath=x5k2kz6i.Default (release)\n\n[General]\nStartWithLastProfile=1\n\
        Version=2\n\n[Install15B76BAA26BA15E7]\nDefault=x5k2kz6i.Default (release)\nLocked=1\n";

    /// The user's `userChrome.css` before tonish: Noctalia's import, then
    /// their own overrides.
    const NOCTALIA_CHROME: &str = "@import \"/home/u/.cache/noctalia/zen-browser/zen-userChrome.css\";\n\
        @import \"/home/u/Dotfiles/.config/zen/zen-userChrome-overrides.css\";\n";

    /// A root with `profiles.ini` holding `ini`, and `prefs.js` in each of
    /// `started`, profiles' folders in it.
    fn root(name: &str, ini: &str, started: &[&str]) -> Folder {
        let root = Folder::new(name);
        fs::write(root.path().join("profiles.ini"), ini).unwrap();
        for profile in started {
            fs::create_dir_all(root.path().join(profile)).unwrap();
            fs::write(root.path().join(profile).join("prefs.js"), "").unwrap();
        }
        root
    }

    /// `put_with` over `root`, and whether it wrote tonish's files and
    /// edited Zen's.
    fn put_in(root: &Folder) -> (bool, bool) {
        let colours = colours("Nord");
        let mut p = Put::new("zen", root.path(), &colours, "sans-serif");
        put_with(&mut p, &[root.path().to_owned()]);
        (p.wrote, p.edited)
    }

    fn read(path: &Path) -> String {
        fs::read_to_string(path).unwrap()
    }

    #[test]
    fn profiles_come_from_profiles_ini_relative_and_absolute() {
        let elsewhere = Folder::new("zen-profile-elsewhere");
        fs::write(elsewhere.path().join("prefs.js"), "").unwrap();
        let ini = format!(
            "{PROFILES}\n[Profile2]\nName=Elsewhere\nPath={}\nIsRelative=0\n",
            elsewhere.path().display()
        );
        let started = ["x5k2kz6i.Default (release)", "n8w6m2wj.Default Profile"];
        let root = root("zen-profiles", &ini, &started);
        let want = [
            root.path().join("n8w6m2wj.Default Profile"),
            root.path().join("x5k2kz6i.Default (release)"),
            elsewhere.path().to_owned(),
        ];
        assert_eq!(profiles(root.path()), want);
        let missing = Folder::new("zen-no-profiles-ini");
        assert_eq!(profiles(missing.path()), Vec::<PathBuf>::new());
    }

    /// As one Zen made but never started in, which holds nothing to style.
    #[test]
    fn a_profile_without_prefs_js_is_skipped() {
        let root = root("zen-unstarted", PROFILES, &["x5k2kz6i.Default (release)"]);
        fs::create_dir_all(root.path().join("n8w6m2wj.Default Profile")).unwrap();
        let want = [root.path().join("x5k2kz6i.Default (release)")];
        assert_eq!(profiles(root.path()), want);
        assert_eq!(put_in(&root), (true, true));
        assert!(!root.path().join("n8w6m2wj.Default Profile/chrome").exists());
    }

    /// Noctalia's, a later import that would win over tonish's, and which
    /// nothing keeps in step, goes.
    #[test]
    fn user_chrome_gets_tonish_s_import_first_in_place_of_noctalia_s() {
        let edited = import(
            Some(NOCTALIA_CHROME),
            "tonish-userChrome.css",
            "zen-userChrome.css",
        );
        let want = "@import \"tonish-userChrome.css\";\n\
            @import \"/home/u/Dotfiles/.config/zen/zen-userChrome-overrides.css\";\n";
        assert_eq!(edited.as_deref(), Some(want));
    }

    /// After tonish's, so that they still win over it.
    #[test]
    fn the_user_s_own_imports_stay_after_tonish_s_in_their_order() {
        let text = "@import \"b.css\";\n@import url(\"a.css\");\n\n#nav-bar { order: 1; }";
        let edited = import(Some(text), "tonish-userChrome.css", "zen-userChrome.css");
        let want = format!("@import \"tonish-userChrome.css\";\n{text}");
        assert_eq!(edited, Some(want));
    }

    /// As in a profile Zen has never been styled in.
    #[test]
    fn a_missing_chrome_folder_and_user_chrome_are_made() {
        let root = root("zen-no-chrome", PROFILES, &["x5k2kz6i.Default (release)"]);
        assert_eq!(put_in(&root), (true, true));
        let chrome = root.path().join("x5k2kz6i.Default (release)/chrome");
        assert_eq!(
            read(&chrome.join("userChrome.css")),
            "@import \"tonish-userChrome.css\";\n"
        );
        assert!(chrome.join("tonish-userChrome.css").is_file());
    }

    /// With tonish's stylesheet for the pages, and Noctalia's for them gone.
    #[test]
    fn user_content_gets_its_import_the_same_way() {
        let root = root("zen-content", PROFILES, &["x5k2kz6i.Default (release)"]);
        let chrome = root.path().join("x5k2kz6i.Default (release)/chrome");
        fs::create_dir_all(&chrome).unwrap();
        let noctalia = "@import \"/home/u/.cache/noctalia/zen-browser/zen-userContent.css\";\n";
        fs::write(chrome.join("userContent.css"), noctalia).unwrap();
        fs::write(chrome.join("userChrome.css"), NOCTALIA_CHROME).unwrap();
        put_in(&root);
        assert_eq!(
            read(&chrome.join("userContent.css")),
            "@import \"tonish-userContent.css\";\n"
        );
        assert!(chrome.join("tonish-userContent.css").is_file());
        let ui = read(&chrome.join("userChrome.css"));
        assert!(!ui.contains("zen-userChrome.css"), "{ui}");
        assert!(!ui.contains("Content"), "{ui}");
    }

    /// Without it Zen reads neither stylesheet, but it stays as the user
    /// or Zen set it.
    #[test]
    fn user_js_gets_the_stylesheets_pref_only_where_nothing_sets_it() {
        let on = "user_pref(\"toolkit.legacyUserProfileCustomizations.stylesheets\", true);";
        let appended = |text: &str| format!("{text}\n{on}\n");
        assert_eq!(stylesheets(None, ""), Some(format!("{on}\n")));
        assert_eq!(stylesheets(Some(on), ""), None);
        assert_eq!(stylesheets(None, on), None, "Zen's own, in prefs.js");
        let spaced = "user_pref( 'toolkit.legacyUserProfileCustomizations.stylesheets' , true ) ;";
        assert_eq!(stylesheets(Some(spaced), ""), None);
        let other = "user_pref(\"browser.tabs.warnOnClose\", false);";
        assert_eq!(stylesheets(Some(other), ""), Some(appended(other)));
        let off = on.replace("true", "false");
        assert_eq!(
            stylesheets(Some(&off), on),
            Some(appended(&off)),
            "user.js wins"
        );

        let root = root("zen-user-js", PROFILES, &["x5k2kz6i.Default (release)"]);
        put_in(&root);
        let user_js = root.path().join("x5k2kz6i.Default (release)/user.js");
        assert_eq!(read(&user_js), format!("{on}\n"));
    }

    /// Nor anything else written, at every change of the colours.
    #[test]
    fn an_import_already_first_is_not_written_again() {
        let root = root("zen-again", PROFILES, &["x5k2kz6i.Default (release)"]);
        let chrome = root.path().join("x5k2kz6i.Default (release)/chrome");
        fs::create_dir_all(&chrome).unwrap();
        fs::write(chrome.join("userChrome.css"), NOCTALIA_CHROME).unwrap();
        assert_eq!(put_in(&root), (true, true));
        let ui = read(&chrome.join("userChrome.css"));
        assert_eq!(put_in(&root), (false, false));
        assert_eq!(read(&chrome.join("userChrome.css")), ui);
        let first = "@import \"tonish-userChrome.css\";\n";
        assert_eq!(
            import(Some(first), "tonish-userChrome.css", "zen-userChrome.css"),
            None
        );
    }

    /// Zen reads them only as it starts, so they hold both sides, and
    /// `prefers-color-scheme` picks one as the desktop's preference changes.
    #[test]
    fn zen_s_stylesheets_hold_both_sides_each_under_its_media_query() {
        let filled = |template: &str, shows_light: bool| {
            let c = Colours {
                shows_light,
                ..colours("Nord")
            };
            let p = Put::new("zen", Path::new("/"), &c, "sans-serif");
            p.render(template).unwrap()
        };
        let c = colours("Nord");
        let surface = |light: bool| {
            let side = if light { &c.light } else { &c.dark };
            let s = side.get("surface").unwrap();
            format!("#{:02x}{:02x}{:02x}", s.r, s.g, s.b)
        };
        assert_ne!(surface(false), surface(true));
        for template in [USER_CHROME, USER_CONTENT] {
            let css = filled(template, false);
            assert_eq!(css, filled(template, true), "the same for either side");
            for (side, light) in [("light", true), ("dark", false)] {
                let block = format!("@media (prefers-color-scheme: {side}) {{");
                let (_, inside) = css.split_once(&block).expect(&block);
                let inside = &inside[..inside.find("@media").unwrap_or(inside.len())];
                assert!(inside.contains(&format!("color-scheme: {side} !important;")));
                let own = format!("--tonish-surface: {};", surface(light));
                assert!(inside.contains(&own), "{side}: {own}");
            }
        }
        let ui = filled(USER_CHROME, false);
        for element in [
            ".zen-browser-generic-background",
            "zen-workspace",
            ".zen-library-space",
        ] {
            assert!(ui.contains(element), "{element}");
        }
        let pages = filled(USER_CONTENT, false);
        let scope = pages
            .lines()
            .find(|l| l.starts_with("@-moz-document"))
            .unwrap();
        assert_eq!(scope, "@-moz-document regexp(\"about:(?!blank).*\"),");
    }

    /// Its id as prefs.js names it, the last of its lines, as Zen writes the
    /// file again whole.
    #[test]
    fn zen_s_theme_comes_from_prefs_js_and_is_the_system_s_without_one() {
        assert_eq!(theme(""), SYSTEM_THEME);
        assert_eq!(
            theme("user_pref(\"browser.startup.page\", 3);\n"),
            SYSTEM_THEME
        );
        let dark = "user_pref(\"extensions.activeThemeID\", \"firefox-compact-dark@mozilla.org\");";
        assert_eq!(theme(dark), "firefox-compact-dark@mozilla.org");
        let both =
            format!("{dark}\nuser_pref(\"extensions.activeThemeID\", \"{SYSTEM_THEME}\");\n");
        assert_eq!(theme(&both), SYSTEM_THEME);
        assert_eq!(
            names_theme("user_pref(\"extensions.activeThemeIDs\", \"x\");"),
            None
        );
    }

    /// The user's own imports stay, and `user.js` keeps the preference
    /// that any stylesheet needs.
    #[test]
    fn zen_switched_off_loses_both_imports_and_both_stylesheets() {
        let profile = "x5k2kz6i.Default (release)";
        let root = root("zen-take-back", PROFILES, &[profile]);
        let chrome = root.path().join(profile).join("chrome");
        fs::create_dir_all(&chrome).unwrap();
        let theirs = "@import \"/home/u/Dotfiles/.config/zen/zen-userChrome-overrides.css\";\n";
        fs::write(chrome.join("userChrome.css"), theirs).unwrap();
        put_in(&root);
        let user_js = read(&root.path().join(profile).join("user.js"));
        let colours = colours("Nord");
        let mut p = Put::new("zen", root.path(), &colours, "sans-serif");
        take_back_with(&mut p, &[root.path().to_owned()]);
        assert!(p.wrote && p.edited);
        assert_eq!(read(&chrome.join("userChrome.css")), theirs);
        assert_eq!(read(&chrome.join("userContent.css")), "");
        assert!(!chrome.join("tonish-userChrome.css").exists());
        assert!(!chrome.join("tonish-userContent.css").exists());
        assert_eq!(read(&root.path().join(profile).join("user.js")), user_js);
        assert!(user_js.contains(STYLESHEETS), "{user_js}");
    }
}
