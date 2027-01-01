//! The colour schemes: tonish's own, the ones it brings, the user's
//! palettes in `~/.config/tonish/palettes`, in Noctalia's file format so
//! that a palette made for Noctalia works here too, and the wallpaper's,
//! which skwd-wall works out ([`skwd_wall`]). Each has a light and a dark
//! side, which the settings pick, or the desktop's preference.

use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex};

use renderer::Rgba;
use serde_json::Value;
use tracing::{debug, warn};

use super::{Theme, skwd_wall};
use crate::sync::lock;
use crate::{desktop, xdg};

/// The schemes tonish brings, as colour values alone, in the palette-file
/// format the user's own palettes are read in. A hyphen in a key is a
/// space in the scheme's name, which the settings match: `Tokyo-Night` is
/// Tokyo Night.
const BUNDLED: &str = include_str!("bundled.json");

/// tonish's own colours, as a palette file in the format of the others,
/// which names every colour a side has.
const OWN: &str = include_str!("tonish.json");

/// tonish's own scheme's name, which the settings ship with.
pub const TONISH: &str = "Tonish";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Tonish,
    Bundled,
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
/// side's [`Theme`] by [`Keys::of`].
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
    /// file reads into a theme, with the text on an accent the surface, as
    /// Noctalia's own palettes have it.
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
/// 0.11), and how far one without mShadow takes it toward black.
const RAISED: f32 = 0.1;
const SHADOW: f32 = 0.75;

fn hex(h: u32) -> Rgba {
    Rgba::from_hex(h, 1.0)
}

/// tonish's own scheme, read once, since every other palette file takes
/// the colours it leaves out from it.
pub(super) fn tonish() -> &'static Scheme {
    static READ: LazyLock<Scheme> = LazyLock::new(|| {
        let file = serde_json::from_str(OWN).unwrap_or_else(|e| {
            warn!("tonish's own colour scheme is broken: {e}");
            Value::Null
        });
        Scheme {
            name: TONISH.into(),
            source: Source::Tonish,
            dark: side_over(&file, "dark", false, None),
            light: side_over(&file, "light", true, None),
        }
    });
    &READ
}

/// One side of a palette file, `which`, as pleama reads it: a file without
/// that side gives its dark side for it, and a file with neither side is a
/// single side, which serves for both.
pub(super) fn side(file: &Value, which: &str, light: bool) -> Palette {
    side_over(file, which, light, Some(&tonish().side(light).theme))
}

/// [`side`], taking from `base` the colours the file neither names nor
/// makes from its others, or black without a base. tonish's own file is
/// read without one, since it names every colour.
fn side_over(file: &Value, which: &str, light: bool, base: Option<&Theme>) -> Palette {
    let d = file.get(which).or_else(|| file.get("dark")).unwrap_or(file);
    let version2 = (file.get("version").and_then(Value::as_i64)).is_some_and(|v| v >= 2);
    let get = |current: &str, version1: &str| colour(d, version2, current, version1);
    let or_base = |found: Option<Rgba>, pick: fn(&Theme) -> Rgba| {
        (found.or_else(|| base.map(pick))).unwrap_or_else(|| hex(0x000000))
    };
    let terminal = terminal(d.get("terminal"), version2);
    let green = terminal.normal[GREEN].or(get("tertiary", "tertiary"));
    let yellow = terminal.normal[YELLOW].or(get("secondary", "secondary"));
    let marks = [
        or_base(green, |b| b.good),
        or_base(yellow, |b| b.alert),
        or_base(get("error", "error"), |b| b.bad),
    ];
    let surface = or_base(get("surface", "surface"), |b| b.surface);
    let on_surface = or_base(get("on_surface", "onSurface"), |b| b.on_surface);
    let secondary = get("tertiary", "tertiary").or(terminal.normal[BLUE]);
    let theme = Theme {
        primary: or_base(get("primary", "primary"), |b| b.primary),
        surface,
        raised: (get("surface_container", "surfaceVariant"))
            .unwrap_or_else(|| surface.mix(on_surface, RAISED)),
        shadow: (get("shadow", "shadow")).unwrap_or_else(|| surface.mix(hex(0x000000), SHADOW)),
        on_surface,
        outline: or_base(get("outline_variant", "outline"), |b| b.outline),
        secondary: or_base(secondary, |b| b.secondary),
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

/// Where the user's palettes are.
fn folders() -> Vec<(PathBuf, Source)> {
    let yours = xdg::config_home().map(|c| (c.join("tonish/palettes"), Source::Yours));
    yours.into_iter().collect()
}

/// Read from the disk on every call, unlike [`all`].
pub fn files() -> Vec<PathBuf> {
    files_in(&folders(), skwd_wall::file().as_deref())
}

/// The palettes in `folders`, each folder's sorted by name, then
/// `wallpaper`, skwd-wall's scheme, where it is.
fn files_in(folders: &[(PathBuf, Source)], wallpaper: Option<&Path>) -> Vec<PathBuf> {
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
    found.extend(wallpaper.filter(|f| f.is_file()).map(Path::to_path_buf));
    found
}

fn read() -> Vec<Scheme> {
    read_in(&folders(), skwd_wall::file().as_deref())
}

pub(super) fn read_in(folders: &[(PathBuf, Source)], wallpaper: Option<&Path>) -> Vec<Scheme> {
    let mut all = vec![tonish().clone()];
    match serde_json::from_str::<Value>(BUNDLED) {
        Ok(Value::Object(map)) => {
            for (name, file) in map.iter().filter(|(n, _)| !n.starts_with('_')) {
                all.push(scheme(name.replace('-', " "), Source::Bundled, file));
            }
        }
        _ => warn!("the bundled colour schemes are broken"),
    }
    // Of two schemes with one name, the first read is kept: the built-in
    // ones, whose names the settings may hold anywhere, then the user's
    // palettes, so that one named skwd-wall goes over skwd-wall's.
    let mut add = |name: &str, source: Source, file: Option<Value>| {
        if let Some(file) = file
            && !all.iter().any(|s| s.name == name)
        {
            all.push(scheme(name.into(), source, &file));
        }
    };
    let files = files_in(folders, wallpaper);
    for (folder, source) in folders {
        for path in files.iter().filter(|p| p.parent() == Some(folder)) {
            let Some(name) = path.file_stem().and_then(|s| s.to_str()) else {
                continue;
            };
            add(name, *source, document(path));
        }
    }
    if let Some(path) = wallpaper.filter(|&p| files.iter().any(|f| f == p)) {
        let palette = document(path).and_then(|doc| {
            let palette = skwd_wall::palette(&doc);
            if palette.is_none() {
                warn!(file = %path.display(), "leaving out a broken colour scheme: no colours");
            }
            palette
        });
        add(skwd_wall::NAME, Source::Yours, palette);
    }
    debug!(schemes = all.len(), "colour schemes read");
    all
}

/// The JSON in `path`: none, with a warning, where it can't be read or
/// isn't JSON.
fn document(path: &Path) -> Option<Value> {
    let text = (std::fs::read_to_string(path))
        .inspect_err(|e| warn!(file = %path.display(), "cannot read a colour scheme: {e}"))
        .ok()?;
    (serde_json::from_str(&text))
        .inspect_err(|e| warn!(file = %path.display(), "leaving out a broken colour scheme: {e}"))
        .ok()
}

static SCHEMES: Mutex<Option<Arc<Vec<Scheme>>>> = Mutex::new(None);

/// Every scheme, read once and kept until [`reread`]. tonish's own comes
/// first, which [`named`] falls back on.
pub fn all() -> Arc<Vec<Scheme>> {
    let mut kept = lock(&SCHEMES);
    kept.get_or_insert_with(|| Arc::new(read())).clone()
}

/// Reads the palettes again, as after one of their files changed.
pub fn reread() {
    *lock(&SCHEMES) = Some(Arc::new(read()));
}

/// The scheme named `name`, or tonish's own where none is.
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
    use crate::testing::{Folder, near};
    use crate::theme::roles::contrast;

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
        let own = named(TONISH);
        assert_eq!(dark.theme.outline, own.dark.theme.outline);
        assert_eq!(dark.theme.raised, hex(0x3b4252));
        assert_eq!(dark.theme.shadow, hex(0x242933));
        let light = side(&file, "light", true);
        assert_eq!(light.theme.surface, hex(0xeceff4));
        assert_eq!(light.theme.primary, own.light.theme.primary);
        assert!(light.theme.light && !dark.theme.light);
    }

    /// From its surface, a step toward its text and most of the way to
    /// black, which the palettes' own come close to.
    #[test]
    fn a_palette_without_a_raised_or_shadow_surface_makes_them_from_its_own() {
        let file = json!({ "dark": { "mSurface": "#2e3440", "mOnSurface": "#eceff4" } });
        let t = side(&file, "dark", false).theme;
        assert_eq!(t.raised, t.surface.mix(t.on_surface, RAISED));
        assert_eq!(t.shadow, t.surface.mix(hex(0x000000), SHADOW));
        assert_eq!((t.raised, t.shadow), (hex(0x414752), hex(0x0c0d10)));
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
            named(TONISH).dark.theme.primary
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
        let all = read_in(&[], None);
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

    /// The desktop tests look for the dark surface and outline and the light
    /// surface by these values, and the accents are picked to read on them.
    #[test]
    fn tonish_s_own_scheme_keeps_its_backgrounds() {
        let own = named(TONISH);
        assert_eq!(own.source, Source::Tonish);
        let sides = [
            (
                &own.dark,
                [0x1c1c21, 0x26262c, 0x1c1c21, 0xf2f2f3, 0xb0b0b5, 0x66676e],
            ),
            (
                &own.light,
                [0xe4e3e8, 0xc3c2cb, 0xcac9cf, 0x19191a, 0x515055, 0x82818a],
            ),
        ];
        for (p, want) in sides {
            let (t, k) = (&p.theme, &p.keys);
            let got = [
                t.surface,
                t.raised,
                t.shadow,
                t.on_surface,
                k.on_surface_variant,
                t.outline,
            ];
            assert_eq!(got, want.map(hex), "light {}", t.light);
            let t = &p.terminal;
            let all = (t.normal.iter()).chain(&t.bright).chain(&t.direct);
            assert_eq!(all.flatten().count(), 22, "light {}", p.theme.light);
        }
    }

    /// At WCAG 2's 4.5:1 for text: the bar's colours and the terminal's on
    /// the surface, and the text on each colour that has text of its own.
    #[test]
    fn tonish_s_colours_read_on_its_surface() {
        let own = named(TONISH);
        for p in [&own.dark, &own.light] {
            let (t, k) = (&p.theme, &p.keys);
            let bar = [t.primary, t.secondary, t.good, t.alert, t.bad];
            let terminal = p.terminal.normal[1..7].iter().flatten().copied();
            let on_surface = (bar.into_iter().chain(terminal)).map(|c| (c, t.surface));
            let on_colours = [
                (k.on_primary, k.primary),
                (k.on_secondary, k.secondary),
                (k.on_tertiary, k.tertiary),
                (k.on_error, k.error),
                (k.on_hover, k.hover),
            ];
            for (text, behind) in on_surface.chain(on_colours) {
                let ratio = contrast(text, behind);
                assert!(ratio >= 4.5, "{text:?} on {behind:?} at {ratio:.2}");
            }
        }
    }

    /// A disk that is nearly full doesn't look like one that is fine: each
    /// two of the bar's colours are far apart in a channel at least, where
    /// shades of one grey are within 40 of each other in all of them.
    #[test]
    fn tonish_s_colours_tell_apart() {
        let own = named(TONISH);
        for t in [&own.dark.theme, &own.light.theme] {
            let colours = [
                ("accent", t.primary),
                ("second", t.secondary),
                ("good", t.good),
                ("alert", t.alert),
                ("bad", t.bad),
            ];
            for (i, (a, one)) in colours.iter().enumerate() {
                for (b, other) in &colours[i + 1..] {
                    let bytes = |c: &Rgba| [c.r, c.g, c.b, c.a];
                    let alike = near(bytes(one), bytes(other), 50);
                    assert!(!alike, "{a} and {b} on light {}", t.light);
                }
            }
        }
    }

    /// Read over a white base and over none, tonish's own file gives the
    /// same colours, so no colour of it is the black that stands in where
    /// neither the file nor a base has one.
    #[test]
    fn tonish_s_own_file_names_every_colour() {
        let file: Value = serde_json::from_str(OWN).unwrap();
        let w = hex(0xffffff);
        let white = Theme {
            primary: w,
            surface: w,
            raised: w,
            shadow: w,
            on_surface: w,
            outline: w,
            secondary: w,
            alert: w,
            good: w,
            bad: w,
            light: false,
        };
        for (which, light) in [("dark", false), ("light", true)] {
            let bare = side_over(&file, which, light, None);
            assert_eq!(
                bare,
                side_over(&file, which, light, Some(&white)),
                "{which}"
            );
        }
    }

    #[test]
    fn a_palette_of_yours_never_goes_over_a_built_in_one() {
        let folder = Folder::new("palettes");
        let yours = folder.path().to_owned();
        let palette = |surface: &str| format!(r#"{{ "dark": {{ "mSurface": "{surface}" }} }}"#);
        fs::write(yours.join("Mine.json"), palette("#111111")).unwrap();
        fs::write(yours.join("Nord.json"), palette("#333333")).unwrap();
        fs::write(yours.join("Broken.json"), "{ not json").unwrap();
        fs::write(yours.join("notes.txt"), "").unwrap();
        let folders = [(yours, Source::Yours)];
        let all = read_in(&folders, None);
        let mine: Vec<&Scheme> = all.iter().filter(|s| s.name == "Mine").collect();
        assert_eq!(mine.len(), 1);
        assert_eq!(mine[0].source, Source::Yours);
        assert_eq!(mine[0].dark.theme.surface, hex(0x111111));
        let nord: Vec<&Scheme> = all.iter().filter(|s| s.name == "Nord").collect();
        assert_eq!(nord.len(), 1);
        assert_eq!(nord[0].source, Source::Bundled);
        assert!(!all.iter().any(|s| s.name == "Broken"));
        assert_eq!(files_in(&folders, None).len(), 3);
    }

    /// tonish's own folder alone: none of Noctalia's.
    #[test]
    fn your_palettes_are_in_tonish_s_own_folder() {
        let folders = folders();
        assert_eq!(folders.len(), 1, "{folders:?}");
        let (folder, source) = &folders[0];
        assert!(folder.ends_with("tonish/palettes"), "{folder:?}");
        assert_eq!(*source, Source::Yours);
    }

    // ── skwd-wall's scheme ───────────────────────────────────────────────────

    const SKWD_WALL: &str = include_str!("fixtures/skwd-wall-scheme.json");

    /// Folder `name` with a folder for the user's palettes and skwd-wall's
    /// scheme file in another, with `scheme` in it where there is one.
    fn with_skwd_wall(
        name: &str,
        scheme: Option<&str>,
    ) -> (Folder, [(PathBuf, Source); 1], PathBuf) {
        let folder = Folder::new(name);
        let (yours, cache) = (folder.path().join("palettes"), folder.path().join("cache"));
        fs::create_dir_all(&yours).unwrap();
        fs::create_dir_all(&cache).unwrap();
        let file = cache.join("scheme.json");
        if let Some(scheme) = scheme {
            fs::write(&file, scheme).unwrap();
        }
        (folder, [(yours, Source::Yours)], file)
    }

    #[test]
    fn skwd_wall_s_scheme_is_yours_unless_a_palette_of_yours_has_its_name() {
        let (_folder, folders, file) = with_skwd_wall("skwd-wall-yours", Some(SKWD_WALL));
        let named = |all: &[Scheme]| -> Vec<Scheme> {
            (all.iter())
                .filter(|s| s.name == skwd_wall::NAME)
                .cloned()
                .collect()
        };
        let wallpaper = named(&read_in(&folders, Some(&file)));
        assert_eq!(wallpaper.len(), 1);
        assert_eq!(wallpaper[0].source, Source::Yours);
        // The wallpaper's surface, as skwd-wall wrote it for Noctalia.
        assert_eq!(wallpaper[0].dark.theme.surface, hex(0x15130c));
        let palette = r##"{ "dark": { "mSurface": "#111111" } }"##;
        fs::write(folders[0].0.join("skwd-wall.json"), palette).unwrap();
        let yours = named(&read_in(&folders, Some(&file)));
        assert_eq!(yours.len(), 1);
        assert_eq!(yours[0].dark.theme.surface, hex(0x111111));
    }

    /// Not JSON, or JSON without colours, or no file at all: no scheme of
    /// skwd-wall's, and every other as it is.
    #[test]
    fn a_broken_skwd_wall_scheme_is_left_out() {
        for scheme in [Some("{ not json"), Some(r#"{ "base16": {} }"#), None] {
            let (_folder, folders, file) = with_skwd_wall("skwd-wall-broken", scheme);
            let all = read_in(&folders, Some(&file));
            assert!(!all.iter().any(|s| s.name == skwd_wall::NAME), "{scheme:?}");
            assert_eq!(all, read_in(&folders, None), "{scheme:?}");
        }
    }

    /// So that the shell watches it, and recolours as skwd-wall writes it.
    #[test]
    fn files_name_skwd_wall_s_scheme_where_it_is() {
        let (_folder, folders, file) = with_skwd_wall("skwd-wall-files", Some(SKWD_WALL));
        fs::write(folders[0].0.join("Mine.json"), "{}").unwrap();
        let mine = folders[0].0.join("Mine.json");
        assert_eq!(
            files_in(&folders, Some(&file)),
            [mine.clone(), file.clone()]
        );
        fs::remove_file(&file).unwrap();
        assert_eq!(files_in(&folders, Some(&file)), [mine]);
    }
}
