//! The system's fonts, as fontconfig picks them for a family and a weight,
//! each loaded at its first use rather than at start, so that tonish starts
//! as fast without text. A font once loaded stays, so that going back to it,
//! as the settings' animations go through families, loads nothing again.

use std::collections::HashMap;
use std::fs;
use std::process::Command;
use std::sync::Mutex;
use std::time::Instant;

use renderer::Font;
use tracing::{debug, warn};

use crate::config;
use crate::sync::lock;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Family {
    /// The settings' family and weight.
    Sans,
    /// The settings' family a step lighter, for what describes a setting.
    Light,
}

/// The text size the settings ship with, `font.size`, which every panel
/// is laid out at and grows with as a whole, and the settings panel too.
pub const SHIPPED: f32 = 13.0;

/// What a line of text is set in: one of tonish's families, or the font
/// fontconfig picks for a pattern, as the list of fonts shows a family in
/// itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Face<'a> {
    Of(Family),
    Named(&'a str),
}

impl From<Family> for Face<'_> {
    fn from(family: Family) -> Self {
        Face::Of(family)
    }
}

pub struct Fonts {
    /// The family chosen, which [`Fonts::weighted`] gives in other weights.
    family: String,
    /// The fontconfig pattern for [`Family::Sans`].
    sans: String,
    light: String,
    /// By pattern. `None` where fontconfig names no font or its file
    /// doesn't load, kept so that a system without it warns once.
    loaded: HashMap<String, Option<Font>>,
}

impl Default for Fonts {
    fn default() -> Self {
        Self {
            family: "sans-serif".into(),
            sans: "sans-serif".into(),
            light: "sans-serif:weight=light".into(),
            loaded: HashMap::new(),
        }
    }
}

impl Fonts {
    /// The text from now on in the family and the weight of `font`.
    pub fn choose(&mut self, font: &config::Font) {
        self.family = font.family.clone();
        self.sans = pattern(&font.family, font.weight);
        self.light = pattern(&font.family, lighter(font.weight));
    }

    /// The pattern of the family chosen at `weight`, for a [`Face::Named`].
    pub fn weighted(&self, weight: u16) -> String {
        pattern(&self.family, weight)
    }

    /// `None` where fontconfig names no font for the family, or its file
    /// doesn't load: text in it then doesn't show.
    pub fn get(&mut self, family: Family) -> Option<&mut Font> {
        self.face(Face::Of(family))
    }

    pub fn face(&mut self, face: Face) -> Option<&mut Font> {
        let pattern = match face {
            Face::Of(Family::Sans) => self.sans.clone(),
            Face::Of(Family::Light) => self.light.clone(),
            Face::Named(pattern) => pattern.to_owned(),
        };
        let pattern = pattern.as_str();
        if !self.loaded.contains_key(pattern) {
            let font = load(pattern)
                .inspect_err(|e| warn!(pattern, "text shows without a font: {e}"))
                .ok();
            self.loaded.insert(pattern.to_owned(), font);
        }
        self.loaded.get_mut(pattern).and_then(Option::as_mut)
    }

    /// How long `text` is in `family`, `size` to the em, or without the
    /// font, a guess from its number of characters, so that what is laid
    /// out before it is drawn still takes some room.
    pub fn measure<'f>(&mut self, face: impl Into<Face<'f>>, text: &str, size: f32) -> f32 {
        match self.face(face.into()) {
            Some(font) => font.width(text, size),
            None => text.chars().count() as f32 * size * 0.6,
        }
    }
}

/// The weight of [`Family::Light`]: two steps of fontconfig's below
/// `weight`, as from regular to light, but never below thin.
fn lighter(weight: u16) -> u16 {
    weight.saturating_sub(200).max(100)
}

/// As fontconfig reads a family and a weight: the family with its special
/// characters escaped, and the weight as the name of fontconfig's own,
/// whose numbers are on a scale of their own.
pub fn pattern(family: &str, weight: u16) -> String {
    let mut out = String::new();
    for c in family.trim().chars() {
        if matches!(c, '\\' | '-' | ':' | ',') {
            out.push('\\');
        }
        out.push(c);
    }
    let name = match weight {
        ..150 => "thin",
        150..250 => "extralight",
        250..350 => "light",
        350..450 => "regular",
        450..550 => "medium",
        550..650 => "semibold",
        650..750 => "bold",
        750..850 => "extrabold",
        _ => "black",
    };
    format!("{out}:weight={name}")
}

/// What fontconfig shows for `family`: the family of the font it picks,
/// or, where it has none called so and picks another, what is wrong.
/// Generic names, such as sans-serif, are always some font. Kept, since the
/// settings panel asks again at every frame it draws the family's field.
pub fn shows(family: &str) -> Result<String, String> {
    static SHOWN: Mutex<Option<HashMap<String, Result<String, String>>>> = Mutex::new(None);
    let mut shown = lock(&SHOWN);
    let shown = shown.get_or_insert_with(HashMap::new);
    if let Some(answer) = shown.get(family) {
        return answer.clone();
    }
    let answer = match_family(family);
    shown.insert(family.to_owned(), answer.clone());
    answer
}

/// Every family fontconfig has a font of that tonish can draw, as
/// `fc-list` names them, after the generic names, which are always some
/// font. Asked once: fonts installed while tonish runs show after a restart.
pub fn families() -> &'static [String] {
    static FAMILIES: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
    FAMILIES.get_or_init(|| {
        let listing = Command::new("fc-list")
            .args(["--format", "%{family[0]}\t%{fontformat}\n"])
            .output()
            .map(|out| String::from_utf8_lossy(&out.stdout).into_owned())
            .unwrap_or_default();
        drawable(&listing)
    })
}

/// The families in `fc-list`'s `listing`, a family and its format on each
/// line, of the formats the renderer's fontdue reads: not bitmap fonts,
/// such as PCF, whose text would not show.
fn drawable(listing: &str) -> Vec<String> {
    let mut names: Vec<String> = (listing.lines())
        .filter_map(|line| line.split_once('\t'))
        .filter(|(_, format)| matches!(format.trim(), "TrueType" | "CFF"))
        .map(|(family, _)| family.trim().to_owned())
        .filter(|family| !family.is_empty())
        .collect();
    names.sort_by_key(|n| n.to_lowercase());
    names.dedup();
    ["sans-serif", "serif", "monospace"]
        .into_iter()
        .map(String::from)
        .chain(names)
        .collect()
}

fn match_family(family: &str) -> Result<String, String> {
    if family.trim().is_empty() {
        return Err("a family needs a name".into());
    }
    let out = Command::new("fc-match")
        .args(["--format=%{family}", &pattern(family, 400)])
        .output()
        .map_err(|e| format!("cannot run fc-match: {e}"))?;
    let names = String::from_utf8_lossy(&out.stdout).into_owned();
    // One family in several languages, separated by commas.
    let names: Vec<&str> = names.split(',').map(str::trim).collect();
    let first = names.first().copied().unwrap_or_default();
    if !out.status.success() || first.is_empty() {
        return Err(format!("fontconfig has no font for {family}"));
    }
    let generic = [
        "sans-serif",
        "sans",
        "serif",
        "monospace",
        "mono",
        "system-ui",
    ];
    let wanted = family.trim();
    if generic.iter().any(|g| g.eq_ignore_ascii_case(wanted))
        || names.iter().any(|n| n.eq_ignore_ascii_case(wanted))
    {
        Ok(first.to_owned())
    } else {
        Err(format!("no font is called {wanted}: it would show {first}"))
    }
}

fn load(pattern: &str) -> Result<Font, String> {
    let started = Instant::now();
    let out = Command::new("fc-match")
        .args(["--format=%{file}", pattern])
        .output()
        .map_err(|e| format!("cannot run fc-match: {e}"))?;
    let path = String::from_utf8_lossy(&out.stdout).into_owned();
    if !out.status.success() || path.is_empty() {
        return Err(format!("fc-match names no font for {pattern}"));
    }
    let bytes = fs::read(&path).map_err(|e| format!("{path}: {e}"))?;
    let font = Font::from_bytes(&bytes).map_err(|e| format!("{path}: {e}"))?;
    debug!(file = %path, took = ?started.elapsed(), "font loaded");
    Ok(font)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_family_chosen_comes_in_other_weights() {
        let mut fonts = Fonts::default();
        assert_eq!(fonts.weighted(700), pattern("sans-serif", 700));
        let font = config::Font {
            family: "Noto Sans".into(),
            size: 13.0,
            weight: 400,
        };
        fonts.choose(&font);
        assert_eq!(fonts.weighted(700), "Noto Sans:weight=bold");
    }

    #[test]
    fn a_family_and_a_weight_are_a_pattern_fontconfig_reads() {
        assert_eq!(pattern("sans-serif", 400), "sans\\-serif:weight=regular");
        assert_eq!(pattern(" Noto Sans ", 700), "Noto Sans:weight=bold");
        assert_eq!(pattern("A:B,C", 100), "A\\:B\\,C:weight=thin");
        assert_eq!(pattern("Inter", 560), "Inter:weight=semibold");
        assert_eq!(pattern("Inter", 900), "Inter:weight=black");
    }

    #[test]
    fn what_describes_a_setting_is_two_steps_lighter_than_the_text_but_never_below_thin() {
        assert_eq!(lighter(400), 200);
        assert_eq!(lighter(700), 500);
        assert_eq!(lighter(250), 100);
        assert_eq!(lighter(100), 100);
        let mut fonts = Fonts::default();
        fonts.choose(&crate::config::Font {
            family: "Inter".into(),
            size: 13.0,
            weight: 600,
        });
        assert_eq!(
            (fonts.sans.as_str(), fonts.light.as_str()),
            ("Inter:weight=semibold", "Inter:weight=regular")
        );
    }

    #[test]
    fn the_list_of_families_leaves_out_bitmap_fonts_and_names_each_once() {
        let listing = "Inter\tTrueType\nmtx\tPCF\nInter\tCFF\nadwaita Sans\tTrueType\n\tCFF\n";
        assert_eq!(
            drawable(listing),
            ["sans-serif", "serif", "monospace", "adwaita Sans", "Inter"]
        );
    }

    #[test]
    fn a_family_fontconfig_has_none_of_is_wrong_and_a_generic_one_is_some_font() {
        if Command::new("fc-match").arg("--version").output().is_err() {
            return;
        }
        assert!(shows("sans-serif").is_ok());
        let wrong = shows("No Such Family Anywhere").unwrap_err();
        assert!(
            wrong.starts_with("no font is called No Such Family Anywhere"),
            "{wrong}"
        );
        assert!(shows("  ").is_err());
    }
}
