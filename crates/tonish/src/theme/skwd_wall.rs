//! The wallpaper's colour scheme, which skwd-wall works out from each
//! wallpaper it applies and writes to `scheme.json` in its cache, by a
//! rename: Material's 50 colour roles, each with a dark and a light side.
//! It is read as the palette file skwd-wall writes from it for Noctalia,
//! so that it looks as it does there.
//!
//! This follows skwd-deck v1.0.0-beta.29: `cache_dir` in skwd-config's
//! `environment.rs` for the cache, `scheme_path` in skwd-wall-core's
//! `theme/application.rs` for the file, and `noctalia_mode` and
//! `terminal_palette` in its `theme_provider/registry.rs` for the palette.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use serde_json::{Map, Value};

use super::schemes::{ANSI, DIRECT};
use crate::xdg;

/// The scheme's name, that of the palette file skwd-wall writes for
/// Noctalia, which the settings may hold.
pub const NAME: &str = "skwd-wall";

/// A palette file's keys, by their names in Noctalia's version 1, and the
/// role each is read from. mOutline is outline, as skwd-wall has it, though
/// Noctalia's version 2 reads it as outline_variant, a fainter line.
const KEYS: [(&str, &str); 16] = [
    ("mPrimary", "primary"),
    ("mOnPrimary", "on_primary"),
    ("mSecondary", "secondary"),
    ("mOnSecondary", "on_secondary"),
    ("mTertiary", "tertiary"),
    ("mOnTertiary", "on_tertiary"),
    ("mError", "error"),
    ("mOnError", "on_error"),
    ("mSurface", "surface"),
    ("mOnSurface", "on_surface"),
    ("mSurfaceVariant", "surface_container"),
    ("mOnSurfaceVariant", "on_surface_variant"),
    ("mOutline", "outline"),
    ("mShadow", "shadow"),
    ("mHover", "tertiary"),
    ("mOnHover", "on_tertiary"),
];

/// The roles the terminal's colours of its own are read from, in
/// [`DIRECT`]'s order.
const TERMINAL: [&str; 6] = [
    "on_surface",
    "surface",
    "on_surface",
    "surface",
    "surface",
    "on_surface",
];

/// The roles the terminal's eight colours are read from, in [`ANSI`]'s
/// order, and their bright ones'.
const NORMAL: [&str; 8] = [
    "surface_container_lowest",
    "error",
    "tertiary",
    "tertiary_fixed",
    "primary",
    "secondary",
    "secondary_fixed",
    "on_surface_variant",
];
const BRIGHT: [&str; 8] = [
    "outline",
    "error_container",
    "tertiary_fixed",
    "tertiary_fixed_dim",
    "primary_fixed",
    "secondary_fixed",
    "secondary_fixed_dim",
    "on_surface",
];

/// The variable that moves skwd-wall's cache.
const VARIABLE: &str = "SKWD_WALL_V2_CACHE";

/// skwd-wall's scheme file, where skwd-wall writes it.
pub fn file() -> Option<PathBuf> {
    Some(cache()?.join("scheme.json"))
}

/// skwd-wall's cache, which the wallpaper's finder reads too. skwd-wall's
/// `paths.cache` setting, which also moves it, isn't followed: that would
/// mean reading skwd-wall's settings as well.
pub fn cache() -> Option<PathBuf> {
    folder(std::env::var_os(VARIABLE), xdg::cache_home().as_deref())
}

/// The folder `var`, [`VARIABLE`], names, where it is absolute, or else
/// skwd-wall's in `cache_home`. skwd-wall reads a relative one from its
/// own working folder, which tonish can't know.
fn folder(var: Option<OsString>, cache_home: Option<&Path>) -> Option<PathBuf> {
    xdg::base(var, cache_home, "skwd-wall-v2")
}

/// skwd-wall's document `doc` as a palette file of Noctalia's version 1:
/// none where it has no colours. A role it lacks leaves its key out, for
/// the side to fill, as for any palette.
pub fn palette(doc: &Value) -> Option<Value> {
    let colors = doc.get("colors")?.as_object()?;
    let file: Map<String, Value> = ["dark", "light"]
        .into_iter()
        .map(|which| (which.to_owned(), side(colors, which)))
        .collect();
    Some(file.into())
}

fn side(colors: &Map<String, Value>, which: &str) -> Value {
    let keyed = |table: &mut dyn Iterator<Item = (&str, &str)>| -> Map<String, Value> {
        table
            .filter_map(|(key, role)| {
                let colour = colors.get(role)?.get(which)?.get("color")?;
                Some((key.to_owned(), colour.clone()))
            })
            .collect()
    };
    let direct = DIRECT.iter().map(|&(_, version1)| version1);
    let mut terminal = keyed(&mut direct.zip(TERMINAL));
    let normal = keyed(&mut ANSI.into_iter().zip(NORMAL));
    let bright = keyed(&mut ANSI.into_iter().zip(BRIGHT));
    terminal.insert("normal".into(), normal.into());
    terminal.insert("bright".into(), bright.into());
    let mut side = keyed(&mut KEYS.into_iter());
    side.insert("terminal".into(), terminal.into());
    side.into()
}

#[cfg(test)]
mod tests {
    use renderer::Rgba;
    use serde_json::json;

    use super::*;
    use crate::theme::schemes::{self, TONISH};

    fn parsed(text: &str) -> Value {
        serde_json::from_str(text).unwrap()
    }

    /// One wallpaper's scheme, and the palette skwd-wall wrote from it for
    /// Noctalia, both taken from a machine with skwd-wall v1.0.0-beta.29.
    #[test]
    fn skwd_wall_s_scheme_reads_as_the_palette_it_wrote_for_noctalia() {
        fn colours(v: &Value) -> usize {
            v.as_object().map_or(1, |m| m.values().map(colours).sum())
        }
        let scheme = parsed(include_str!("fixtures/skwd-wall-scheme.json"));
        let written = parsed(include_str!("fixtures/skwd-wall-palette.json"));
        assert_eq!(colours(&written), 76);
        assert_eq!(palette(&scheme), Some(written));
    }

    #[test]
    fn a_document_without_colours_is_no_palette() {
        let base16 = json!({ "base16": { "base00": "#100e08" } });
        for doc in [json!({}), json!({ "colors": [] }), base16, json!([])] {
            assert_eq!(palette(&doc), None, "{doc}");
        }
    }

    /// As a palette file's, which the side fills from tonish's own.
    #[test]
    fn a_role_the_document_lacks_is_left_for_the_side_to_fill() {
        let doc = json!({ "colors": { "primary": {
            "dark": { "color": "#e1c55a" },
            "light": { "color": "#6f5d00" },
        } } });
        let file = palette(&doc).unwrap();
        let dark = &file["dark"];
        assert_eq!(dark["mPrimary"], "#e1c55a");
        assert_eq!(dark["terminal"]["normal"]["blue"], "#e1c55a");
        assert_eq!(dark.get("mSurface"), None);
        assert_eq!(dark["terminal"]["normal"].get("black"), None);
        assert_eq!(file["light"]["mPrimary"], "#6f5d00");
        let side = schemes::side(&file, "dark", false).theme;
        assert_eq!(side.primary, Rgba::from_hex(0xe1c55a, 1.0));
        assert_eq!(side.surface, schemes::named(TONISH).dark.theme.surface);
    }

    #[test]
    fn skwd_wall_s_cache_is_its_own_variable_or_in_the_cache_home() {
        let home = Some(Path::new("/home/u/.cache"));
        let own = Some(PathBuf::from("/run/skwd"));
        assert_eq!(folder(Some("/run/skwd".into()), home), own);
        let default = Some(PathBuf::from("/home/u/.cache/skwd-wall-v2"));
        assert_eq!(folder(None, home), default);
        assert_eq!(folder(Some("relative".into()), home), default);
        assert_eq!(folder(None, None), None);
    }
}
