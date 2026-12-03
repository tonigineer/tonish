//! The colour schemes, as pleama has them: tonish's own, Noctalia's built-in
//! ones, and the palettes on this machine in Noctalia's format, so that what
//! is made for Noctalia works here too: the community's, as Noctalia
//! downloads them, and the user's own, such as those skwd-wall writes from
//! the wallpaper. Each has a light and a dark side, which the settings pick,
//! or the desktop's preference.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use renderer::Rgba;
use serde_json::Value;
use tracing::{debug, warn};

use super::Theme;
use crate::sync::lock;
use crate::{desktop, xdg};

/// Noctalia's built-in palettes, from pleama's `themes/noctalia.json`, which
/// took them from noctalia-dev/noctalia v5.3.0 (MIT).
const NOCTALIA: &str = include_str!("noctalia.json");

/// The built-in scheme's name, which the settings ship with.
pub const TONISH: &str = "Tonish";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Tonish,
    Noctalia,
    Community,
    Yours,
}

/// One side of a scheme. `marks` are its colours for good, so-so and bad, in
/// that order, which only the picker shows.
#[derive(Clone, Debug, PartialEq)]
pub struct Palette {
    pub theme: Theme,
    pub marks: [Rgba; 3],
}

#[derive(Clone, Debug, PartialEq)]
pub struct Scheme {
    pub name: String,
    pub source: Source,
    pub dark: Palette,
    pub light: Palette,
}

impl Scheme {
    pub fn side(&self, light: bool) -> &Palette {
        if light { &self.light } else { &self.dark }
    }
}

/// How far a palette without mSurfaceVariant raises its surface toward its
/// text, about as far as Noctalia's own palettes raise theirs (0.07 to
/// 0.11), and how far one without mShadow takes it toward black. tonish's
/// own sides are made the same way.
const RAISED: f32 = 0.1;
const SHADOW: f32 = 0.75;

fn hex(h: u32) -> Rgba {
    Rgba::from_hex(h, 1.0)
}

pub fn tonish_dark() -> Theme {
    Theme {
        primary: hex(0xc9a96e),
        surface: hex(0x111318),
        raised: hex(0x27282b),
        shadow: hex(0x040506),
        on_surface: hex(0xe8e3d8),
        outline: hex(0x3a3e48),
        secondary: hex(0x7fa7d9),
        alert: hex(0xd9b45a),
        good: hex(0x8fbf7f),
        bad: hex(0xd9665a),
        light: false,
    }
}

/// Pleama's light side. Its sand is deeper than the dark side's, which
/// would be too faint on a light surface for the text written in it.
fn tonish_light() -> Theme {
    Theme {
        primary: hex(0xa07c3c),
        surface: hex(0xf1eee8),
        raised: hex(0xdcdad5),
        shadow: hex(0x3c3c3a),
        on_surface: hex(0x22252a),
        outline: hex(0xc8c3b8),
        secondary: hex(0x3d6fa8),
        alert: hex(0x9a7417),
        good: hex(0x3f8a52),
        bad: hex(0xb4483a),
        light: true,
    }
}

fn tonish() -> Scheme {
    Scheme {
        name: TONISH.into(),
        source: Source::Tonish,
        dark: Palette {
            theme: tonish_dark(),
            marks: [hex(0x8fbf7f), hex(0xd9b45a), hex(0xd9665a)],
        },
        light: Palette {
            theme: tonish_light(),
            marks: [hex(0x3f8a52), hex(0x9a7417), hex(0xb4483a)],
        },
    }
}

/// One side of a palette file, `which`, as pleama reads it: a file without
/// that side gives its dark side for it, and a file with neither side is a
/// single side, which serves for both.
fn side(file: &Value, which: &str, light: bool) -> Palette {
    let d = file.get(which).or_else(|| file.get("dark")).unwrap_or(file);
    let base = if light { tonish_light() } else { tonish_dark() };
    let get = |key: &str| d.get(key).and_then(Value::as_str).and_then(parse);
    let term = |key: &str| {
        (d.pointer(&format!("/terminal/normal/{key}")))
            .and_then(Value::as_str)
            .and_then(parse)
    };
    let fallback = tonish().side(light).marks;
    let marks = [
        term("green").or(get("mTertiary")).unwrap_or(fallback[0]),
        term("yellow").or(get("mSecondary")).unwrap_or(fallback[1]),
        get("mError").unwrap_or(fallback[2]),
    ];
    let surface = get("mSurface").unwrap_or(base.surface);
    let on_surface = get("mOnSurface").unwrap_or(base.on_surface);
    Palette {
        theme: Theme {
            primary: get("mPrimary").unwrap_or(base.primary),
            surface,
            raised: get("mSurfaceVariant").unwrap_or_else(|| surface.mix(on_surface, RAISED)),
            shadow: get("mShadow").unwrap_or_else(|| surface.mix(hex(0x000000), SHADOW)),
            on_surface,
            outline: get("mOutline").unwrap_or(base.outline),
            secondary: (get("mTertiary").or(term("blue"))).unwrap_or(base.secondary),
            alert: marks[1],
            good: marks[0],
            bad: marks[2],
            light,
        },
        marks,
    }
}

fn parse(text: &str) -> Option<Rgba> {
    let digits = text.strip_prefix('#').filter(|d| d.len() == 6)?;
    u32::from_str_radix(digits, 16).ok().map(hex)
}

fn scheme(name: String, source: Source, file: &Value) -> Scheme {
    Scheme {
        name,
        source,
        dark: side(file, "dark", false),
        light: side(file, "light", true),
    }
}

/// Where the palettes on this machine are, in the order they are read.
fn folders() -> Vec<(PathBuf, Source)> {
    let yours = xdg::config_home().map(|c| (c.join("noctalia/palettes"), Source::Yours));
    let community =
        (xdg::cache_home()).map(|c| (c.join("noctalia/community-palettes"), Source::Community));
    yours.into_iter().chain(community).collect()
}

/// Read from the disk on every call, unlike [`all`].
pub fn files() -> Vec<PathBuf> {
    files_in(&folders())
}

fn files_in(folders: &[(PathBuf, Source)]) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for (folder, _) in folders {
        let Ok(entries) = std::fs::read_dir(folder) else {
            continue;
        };
        let mut files: Vec<_> = (entries.flatten())
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|e| e == "json"))
            .collect();
        files.sort();
        found.extend(files);
    }
    found
}

fn read() -> Vec<Scheme> {
    read_in(&folders())
}

fn read_in(folders: &[(PathBuf, Source)]) -> Vec<Scheme> {
    let mut all = vec![tonish()];
    match serde_json::from_str::<Value>(NOCTALIA) {
        Ok(Value::Object(map)) => {
            for (name, file) in map.iter().filter(|(n, _)| !n.starts_with('_')) {
                all.push(scheme(name.replace('-', " "), Source::Noctalia, file));
            }
        }
        _ => warn!("Noctalia's built-in schemes are broken"),
    }
    let files = files_in(folders);
    for (folder, source) in folders {
        for path in files.iter().filter(|p| p.parent() == Some(folder)) {
            let Some(name) = path.file_stem().and_then(|s| s.to_str()) else {
                continue;
            };
            let text = match std::fs::read_to_string(path) {
                Ok(text) => text,
                Err(e) => {
                    warn!(file = %path.display(), "cannot read a colour scheme: {e}");
                    continue;
                }
            };
            match serde_json::from_str::<Value>(&text) {
                // Of two schemes with one name, the first read is kept: the
                // built-in ones, whose names the settings may hold anywhere,
                // then the user's own, over a download of the same name.
                Ok(file) if !all.iter().any(|s| s.name == name) => {
                    all.push(scheme(name.into(), *source, &file))
                }
                Ok(_) => {}
                Err(e) => warn!(file = %path.display(), "leaving out a broken colour scheme: {e}"),
            }
        }
    }
    debug!(schemes = all.len(), "colour schemes read");
    all
}

static SCHEMES: Mutex<Option<Arc<Vec<Scheme>>>> = Mutex::new(None);

/// Every scheme, read once and kept until [`reread`]. The built-in one comes
/// first, which [`named`] falls back on.
pub fn all() -> Arc<Vec<Scheme>> {
    let mut kept = lock(&SCHEMES);
    kept.get_or_insert_with(|| Arc::new(read())).clone()
}

/// Reads the palettes again, as after one of their files changed.
pub fn reread() {
    *lock(&SCHEMES) = Some(Arc::new(read()));
}

/// The scheme named `name`, or the built-in one where none is.
pub fn named(name: &str) -> Scheme {
    let all = all();
    match all.iter().find(|s| s.name == name) {
        Some(s) => s.clone(),
        None => {
            debug!(scheme = %name, "no such colour scheme, so the built-in one");
            all[0].clone()
        }
    }
}

/// The file to watch for the desktop's preference, dconf's database, which
/// changes with it whatever sets it. None where there is no dconf folder.
pub fn dconf() -> Option<PathBuf> {
    let file = xdg::config_home()?.join("dconf/user");
    file.parent().is_some_and(Path::is_dir).then_some(file)
}

/// The desktop's light or dark preference, GNOME's color-scheme, which the
/// settings portal hands apps. It runs gsettings to ask.
///
/// No preference, or no gsettings, counts as dark, tonish's own side. GTK's
/// apps and pleama take no preference as light, but every desktop test runs
/// on a fresh desktop without one, which would turn tonish light.
pub fn desktop_light() -> bool {
    desktop::interface("color-scheme").is_some_and(|s| s == "prefer-light")
}

#[cfg(test)]
mod tests {
    use std::fs;

    use serde_json::json;

    use super::*;
    use crate::testing::Folder;

    #[test]
    fn a_palette_gives_its_colours_and_tonish_s_where_it_has_none() {
        let file = json!({
            "dark": {
                "mPrimary": "#8fbcbb",
                "mSurface": "#2e3440",
                "mOnSurface": "#eceff4",
                "mSurfaceVariant": "#3b4252",
                "mShadow": "#242933",
                "mError": "#bf616a",
                "terminal": { "normal": { "green": "#a3be8c", "yellow": "#ebcb8b" } },
            },
            "light": { "mSurface": "#eceff4" },
        });
        let dark = side(&file, "dark", false);
        assert_eq!(dark.theme.surface, hex(0x2e3440));
        assert_eq!(dark.theme.primary, hex(0x8fbcbb));
        assert_eq!(dark.theme.alert, hex(0xebcb8b));
        assert_eq!(dark.marks, [hex(0xa3be8c), hex(0xebcb8b), hex(0xbf616a)]);
        let t = &dark.theme;
        assert_eq!([t.good, t.alert, t.bad], dark.marks, "the theme's marks");
        assert_eq!(dark.theme.outline, tonish_dark().outline);
        assert_eq!(dark.theme.raised, hex(0x3b4252));
        assert_eq!(dark.theme.shadow, hex(0x242933));
        let light = side(&file, "light", true);
        assert_eq!(light.theme.surface, hex(0xeceff4));
        assert_eq!(light.theme.primary, tonish_light().primary);
        assert!(light.theme.light && !dark.theme.light);
    }

    /// From its surface, a step toward its text and most of the way to
    /// black, as tonish's own sides are made, which the palettes' own come
    /// close to.
    #[test]
    fn a_palette_without_a_raised_or_shadow_surface_makes_them_from_its_own() {
        let file = json!({ "dark": { "mSurface": "#2e3440", "mOnSurface": "#eceff4" } });
        let t = side(&file, "dark", false).theme;
        let black = hex(0x000000);
        assert_eq!(t.raised, t.surface.mix(t.on_surface, RAISED));
        assert_eq!(t.shadow, t.surface.mix(black, SHADOW));
        assert_eq!((t.raised, t.shadow), (hex(0x414752), hex(0x0c0d10)));
        for t in [tonish_dark(), tonish_light()] {
            assert_eq!(t.raised, t.surface.mix(t.on_surface, RAISED), "{}", t.light);
            assert_eq!(t.shadow, t.surface.mix(black, SHADOW), "{}", t.light);
        }
    }

    #[test]
    fn a_file_of_one_side_serves_for_both() {
        let flat = json!({ "mSurface": "#102030" });
        assert_eq!(side(&flat, "light", true).theme.surface, hex(0x102030));
        let dark_only = json!({ "dark": { "mSurface": "#102030" } });
        assert_eq!(side(&dark_only, "light", true).theme.surface, hex(0x102030));
    }

    #[test]
    fn a_colour_is_six_hex_digits_after_a_hash() {
        assert_eq!(parse("#2e3440"), Some(hex(0x2e3440)));
        for wrong in ["#fff", "2e3440", "#2e344g", "#2e344000"] {
            assert_eq!(parse(wrong), None, "{wrong}");
        }
    }

    #[test]
    fn the_built_in_schemes_come_first_and_a_name_none_has_is_tonish_s() {
        let all = read_in(&[]);
        assert_eq!(all[0].name, TONISH);
        let names: Vec<&str> = all.iter().map(|s| s.name.as_str()).collect();
        assert!(
            names.contains(&"Nord") && names.contains(&"Tokyo Night"),
            "{names:?}"
        );
        assert!(all[1..].iter().all(|s| s.source == Source::Noctalia));
        assert_eq!(named("no such scheme").name, TONISH);
    }

    #[test]
    fn the_user_s_palette_goes_over_a_download_but_never_over_a_built_in_one() {
        let folder = Folder::new("palettes");
        let (yours, community) = (folder.path().join("yours"), folder.path().join("community"));
        fs::create_dir_all(&yours).unwrap();
        fs::create_dir_all(&community).unwrap();
        let palette = |surface: &str| format!(r#"{{ "dark": {{ "mSurface": "{surface}" }} }}"#);
        fs::write(yours.join("Mine.json"), palette("#111111")).unwrap();
        fs::write(community.join("Mine.json"), palette("#222222")).unwrap();
        fs::write(community.join("Nord.json"), palette("#333333")).unwrap();
        fs::write(community.join("Broken.json"), "{ not json").unwrap();
        fs::write(community.join("notes.txt"), "").unwrap();
        let folders = [(yours, Source::Yours), (community, Source::Community)];
        let all = read_in(&folders);
        let mine: Vec<&Scheme> = all.iter().filter(|s| s.name == "Mine").collect();
        assert_eq!(mine.len(), 1);
        assert_eq!(mine[0].source, Source::Yours);
        assert_eq!(mine[0].dark.theme.surface, hex(0x111111));
        let nord = all.iter().find(|s| s.name == "Nord").unwrap();
        assert_eq!(nord.source, Source::Noctalia);
        assert!(!all.iter().any(|s| s.name == "Broken"));
        assert_eq!(files_in(&folders).len(), 4);
    }
}
