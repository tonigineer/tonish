//! The colour schemes: tonish's own, the ones it brings, and the palettes
//! on this machine in Noctalia's format, so that what is made for Noctalia
//! works here too: the community's, as Noctalia downloads them, and the
//! user's own, such as those skwd-wall writes from the wallpaper. Each has a
//! light and a dark side, which the settings pick, or the desktop's
//! preference.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use renderer::Rgba;
use serde_json::Value;
use tracing::{debug, warn};

use super::Theme;
use crate::sync::lock;
use crate::{desktop, xdg};

/// The schemes tonish brings, as colour values alone, in the palette-file
/// format the user's own palettes are read in. A hyphen in a key is a
/// space in the scheme's name, which the settings match: `Tokyo-Night` is
/// Tokyo Night.
const BUNDLED: &str = include_str!("bundled.json");

/// The built-in scheme's name, which the settings ship with.
pub const TONISH: &str = "Tonish";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Tonish,
    Bundled,
    Community,
    Yours,
}

/// One side of a scheme. `marks` are its colours for good, so-so and bad, in
/// that order, which only the picker shows. `keys` and `terminal` are what
/// the other apps' colours are grown from, in [`roles`](super::roles).
#[derive(Clone, Debug, PartialEq)]
pub struct Palette {
    pub theme: Theme,
    pub marks: [Rgba; 3],
    pub keys: Keys,
    pub terminal: Terminal,
}

/// The sixteen colours a palette file in Noctalia's format names, by their
/// names in its version 2. Where a file leaves one out, it is made from the
/// side's [`Theme`], as [`Keys::of`] makes tonish's own.
#[derive(Clone, Debug, PartialEq)]
pub struct Keys {
    pub primary: Rgba,
    pub on_primary: Rgba,
    pub secondary: Rgba,
    pub on_secondary: Rgba,
    pub tertiary: Rgba,
    pub on_tertiary: Rgba,
    pub error: Rgba,
    pub on_error: Rgba,
    pub surface: Rgba,
    pub on_surface: Rgba,
    /// Version 1's mSurfaceVariant.
    pub surface_container: Rgba,
    pub on_surface_variant: Rgba,
    /// Version 1's mOutline.
    pub outline_variant: Rgba,
    pub shadow: Rgba,
    pub hover: Rgba,
    pub on_hover: Rgba,
}

/// How far a side's dimmer text is from its text toward its surface, where
/// it has none of its own, about as far as Noctalia's palettes have it.
const VARIANT: f32 = 0.3;

impl Keys {
    /// The keys `theme` stands for: the inverse of what a side of a palette
    /// file reads into a theme, so that tonish's own scheme reads back as
    /// itself, and the text on an accent the surface, as Noctalia's own
    /// palettes have it.
    pub fn of(t: &Theme) -> Self {
        Self {
            primary: t.primary,
            on_primary: t.surface,
            secondary: t.alert,
            on_secondary: t.surface,
            tertiary: t.secondary,
            on_tertiary: t.surface,
            error: t.bad,
            on_error: t.surface,
            surface: t.surface,
            on_surface: t.on_surface,
            surface_container: t.raised,
            on_surface_variant: t.on_surface.mix(t.surface, VARIANT),
            outline_variant: t.outline,
            shadow: t.shadow,
            hover: t.secondary,
            on_hover: t.surface,
        }
    }
}

/// A palette file's terminal colours, each where the file has it, which
/// [`roles`](super::roles) fills in where it hasn't.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Terminal {
    /// In ANSI's order, as [`ANSI`] names them.
    pub normal: [Option<Rgba>; 8],
    pub bright: [Option<Rgba>; 8],
    /// As [`DIRECT`] names them.
    pub direct: [Option<Rgba>; 6],
}

/// The terminal's eight colours, as a palette file and the templates name
/// them.
pub const ANSI: [&str; 8] = [
    "black", "red", "green", "yellow", "blue", "magenta", "cyan", "white",
];
pub const GREEN: usize = 2;
pub const YELLOW: usize = 3;
pub const BLUE: usize = 4;

/// The terminal's colours of its own, by their names in version 2 and in
/// version 1.
pub const DIRECT: [(&str, &str); 6] = [
    ("foreground", "foreground"),
    ("background", "background"),
    ("cursor", "cursor"),
    ("cursor_text", "cursorText"),
    ("selection_fg", "selectionFg"),
    ("selection_bg", "selectionBg"),
];
pub const FOREGROUND: usize = 0;
pub const BACKGROUND: usize = 1;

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
    let own = |theme: Theme, marks| Palette {
        keys: Keys::of(&theme),
        theme,
        marks,
        terminal: Terminal::default(),
    };
    Scheme {
        name: TONISH.into(),
        source: Source::Tonish,
        dark: own(tonish_dark(), [hex(0x8fbf7f), hex(0xd9b45a), hex(0xd9665a)]),
        light: own(
            tonish_light(),
            [hex(0x3f8a52), hex(0x9a7417), hex(0xb4483a)],
        ),
    }
}

/// One side of a palette file, `which`, as pleama reads it: a file without
/// that side gives its dark side for it, and a file with neither side is a
/// single side, which serves for both.
pub(super) fn side(file: &Value, which: &str, light: bool) -> Palette {
    let d = file.get(which).or_else(|| file.get("dark")).unwrap_or(file);
    let version2 = (file.get("version").and_then(Value::as_i64)).is_some_and(|v| v >= 2);
    let base = if light { tonish_light() } else { tonish_dark() };
    let get = |current: &str, version1: &str| colour(d, version2, current, version1);
    let terminal = terminal(d.get("terminal"), version2);
    let fallback = tonish().side(light).marks;
    let marks = [
        (terminal.normal[GREEN].or(get("tertiary", "tertiary"))).unwrap_or(fallback[0]),
        (terminal.normal[YELLOW].or(get("secondary", "secondary"))).unwrap_or(fallback[1]),
        get("error", "error").unwrap_or(fallback[2]),
    ];
    let surface = get("surface", "surface").unwrap_or(base.surface);
    let on_surface = get("on_surface", "onSurface").unwrap_or(base.on_surface);
    let theme = Theme {
        primary: get("primary", "primary").unwrap_or(base.primary),
        surface,
        raised: (get("surface_container", "surfaceVariant"))
            .unwrap_or_else(|| surface.mix(on_surface, RAISED)),
        shadow: (get("shadow", "shadow")).unwrap_or_else(|| surface.mix(hex(0x000000), SHADOW)),
        on_surface,
        outline: get("outline_variant", "outline").unwrap_or(base.outline),
        secondary: (get("tertiary", "tertiary").or(terminal.normal[BLUE]))
            .unwrap_or(base.secondary),
        alert: marks[1],
        good: marks[0],
        bad: marks[2],
        light,
    };
    let made = Keys::of(&theme);
    let key = |current: &str, version1: &str, made: Rgba| get(current, version1).unwrap_or(made);
    let keys = Keys {
        primary: theme.primary,
        on_primary: key("on_primary", "onPrimary", made.on_primary),
        secondary: key("secondary", "secondary", made.secondary),
        on_secondary: key("on_secondary", "onSecondary", made.on_secondary),
        tertiary: key("tertiary", "tertiary", made.tertiary),
        on_tertiary: key("on_tertiary", "onTertiary", made.on_tertiary),
        error: theme.bad,
        on_error: key("on_error", "onError", made.on_error),
        surface,
        on_surface,
        surface_container: theme.raised,
        on_surface_variant: key(
            "on_surface_variant",
            "onSurfaceVariant",
            made.on_surface_variant,
        ),
        outline_variant: theme.outline,
        shadow: theme.shadow,
        hover: key("hover", "hover", made.hover),
        on_hover: key("on_hover", "onHover", made.on_hover),
    };
    Palette {
        theme,
        marks,
        keys,
        terminal,
    }
}

/// Colour `current` of `d`, by its name in version 2 of Noctalia's format,
/// or in version 1 by `version1`, with an m before it capitalised, then
/// without, as Noctalia reads version 1 (`renameVersion1Key` in
/// `fixed_palette_json.cpp`, v5.7.0). A file is version 1 unless it says
/// otherwise, and version 1 names are read from version 1 files alone,
/// since two of them name other colours in version 2: mOutline is
/// outline_variant there, and outline a colour of its own.
fn colour(d: &Value, version2: bool, current: &str, version1: &str) -> Option<Rgba> {
    let get = |key: &str| d.get(key).and_then(Value::as_str).and_then(parse);
    if version2 {
        return get(current);
    }
    let mut chars = version1.chars();
    let prefixed: String = (chars.next().into_iter())
        .flat_map(char::to_uppercase)
        .chain(chars)
        .collect();
    get(&format!("m{prefixed}")).or_else(|| get(version1))
}

fn terminal(t: Option<&Value>, version2: bool) -> Terminal {
    let Some(t) = t else {
        return Terminal::default();
    };
    let group = |name: &str| {
        let g = t.get(name);
        ANSI.map(|key| g.and_then(|g| colour(g, version2, key, key)))
    };
    Terminal {
        normal: group("normal"),
        bright: group("bright"),
        direct: DIRECT.map(|(current, version1)| colour(t, version2, current, version1)),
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

pub(super) fn read_in(folders: &[(PathBuf, Source)]) -> Vec<Scheme> {
    let mut all = vec![tonish()];
    match serde_json::from_str::<Value>(BUNDLED) {
        Ok(Value::Object(map)) => {
            for (name, file) in map.iter().filter(|(n, _)| !n.starts_with('_')) {
                all.push(scheme(name.replace('-', " "), Source::Bundled, file));
            }
        }
        _ => warn!("the bundled colour schemes are broken"),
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
    desktop::interface(desktop::COLOR_SCHEME).is_some_and(|s| s == desktop::color_scheme(true))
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

    /// Every key a version 1 file names by its old name, which version 2
    /// renames: mSurfaceVariant and mOutline to other roles, and the
    /// terminal's in camel case to snake case. A version 2 file's own
    /// `outline` is another colour, which the palette's outline isn't.
    #[test]
    fn version_one_and_two_keys_read_alike() {
        let one = json!({
            "dark": {
                "mPrimary": "#8fbcbb",
                "mOnPrimary": "#2e3440",
                "mSurface": "#2e3440",
                "mOnSurfaceVariant": "#d8dee9",
                "mSurfaceVariant": "#3b4252",
                "mOutline": "#4c566a",
                "mHover": "#88c0d0",
                "terminal": {
                    "normal": { "red": "#bf616a" },
                    "bright": { "red": "#d08770" },
                    "cursorText": "#2e3440",
                    "selectionBg": "#434c5e",
                },
            },
        });
        let two = json!({
            "version": 2,
            "dark": {
                "primary": "#8fbcbb",
                "on_primary": "#2e3440",
                "surface": "#2e3440",
                "on_surface_variant": "#d8dee9",
                "surface_container": "#3b4252",
                "outline_variant": "#4c566a",
                "outline": "#ff0000",
                "hover": "#88c0d0",
                "terminal": {
                    "normal": { "red": "#bf616a" },
                    "bright": { "red": "#d08770" },
                    "cursor_text": "#2e3440",
                    "selection_bg": "#434c5e",
                },
            },
        });
        let (one, two) = (side(&one, "dark", false), side(&two, "dark", false));
        assert_eq!(one, two);
        let k = &two.keys;
        assert_eq!((k.primary, k.on_primary), (hex(0x8fbcbb), hex(0x2e3440)));
        assert_eq!(k.surface_container, hex(0x3b4252));
        assert_eq!(k.outline_variant, hex(0x4c566a));
        assert_eq!(
            (k.on_surface_variant, k.hover),
            (hex(0xd8dee9), hex(0x88c0d0))
        );
        let t = &two.terminal;
        assert_eq!(
            (t.normal[1], t.bright[1]),
            (Some(hex(0xbf616a)), Some(hex(0xd08770)))
        );
        assert_eq!(t.direct[3], Some(hex(0x2e3440)), "cursor text");
        assert_eq!(t.direct[5], Some(hex(0x434c5e)), "selection background");
        // A version 1 name in a version 2 file is no key of it.
        let mixed = json!({ "version": 2, "dark": { "mPrimary": "#8fbcbb" } });
        assert_eq!(
            side(&mixed, "dark", false).keys.primary,
            tonish_dark().primary
        );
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
        assert!(all[1..].iter().all(|s| s.source == Source::Bundled));
        assert_eq!(named("no such scheme").name, TONISH);
    }

    /// The nine, each with every colour value it was brought with: the
    /// checksum is FNV-1a's, 64 bits, of every value's line,
    /// `<scheme>/<side>/<key>…=<value>`, sorted and joined by line ends.
    #[test]
    fn the_bundled_schemes_are_the_nine_with_their_colours() {
        fn lines(value: &Value, path: String, out: &mut Vec<String>) {
            match value {
                Value::Object(map) => {
                    for (key, value) in map {
                        lines(value, format!("{path}/{key}"), out);
                    }
                }
                Value::String(colour) => out.push(format!("{path}={colour}")),
                other => panic!("{path} is {other}, not a colour"),
            }
        }
        let file: Value = serde_json::from_str(BUNDLED).unwrap();
        let schemes: Vec<_> = (file.as_object().unwrap().iter())
            .filter(|(name, _)| !name.starts_with('_'))
            .collect();
        let names: Vec<_> = schemes.iter().map(|(name, _)| name.as_str()).collect();
        assert_eq!(
            names,
            [
                "Ayu",
                "Catppuccin",
                "Dracula",
                "Eldritch",
                "Gruvbox",
                "Kanagawa",
                "Nord",
                "Rosé Pine",
                "Tokyo-Night",
            ]
        );
        let mut out = Vec::new();
        for (name, scheme) in schemes {
            lines(scheme, name.clone(), &mut out);
        }
        out.sort();
        assert_eq!(out.len(), 432);
        let fnv = (out.join("\n").bytes()).fold(0xcbf2_9ce4_8422_2325_u64, |h, b| {
            (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
        });
        assert_eq!(fnv, 0xadc1_9da5_c1d8_4c03);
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
        assert_eq!(nord.source, Source::Bundled);
        assert!(!all.iter().any(|s| s.name == "Broken"));
        assert_eq!(files_in(&folders).len(), 4);
    }
}
