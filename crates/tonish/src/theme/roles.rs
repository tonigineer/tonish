//! A side of a scheme grown into every colour role the other apps'
//! templates name, as Noctalia grows a fixed palette: the Material roles,
//! such as `primary_container` and `surface_container_high`, `hover`, and
//! the terminal's.
//!
//! Ported from Noctalia v5.7.0 (`expandFixedPaletteMode` and
//! `synthesizeTerminalPaletteTokens` in `src/theme/fixed_palette.cpp`, the
//! contrast in `src/theme/contrast.cpp` and the HSL in
//! `src/theme/color.cpp`), which is under the MIT licence:
//!
//! Copyright (c) 2026 Noctalia Authors
//!
//! Its permission notice is in `assets/app-colours/LICENSE-noctalia`.
//!
//! The terminal's colours that a palette leaves out follow rules of
//! tonish's own, in HSL, where Noctalia's work in HCT, whose port would cost
//! more than these few colours are worth.

use std::collections::BTreeMap;

use renderer::Rgba;

use super::schemes::Palette;

/// Every role by its name in the templates, `{{colors.<name>.…}}`.
#[derive(Clone, Debug, PartialEq)]
pub struct Roles(BTreeMap<&'static str, Rgba>);

impl Roles {
    pub fn get(&self, name: &str) -> Option<Rgba> {
        self.0.get(name).copied()
    }

    pub fn names(&self) -> impl Iterator<Item = &'static str> + '_ {
        self.0.keys().copied()
    }

    fn set(&mut self, name: &'static str, c: Rgba) {
        self.0.insert(name, c);
    }
}

/// The terminal's roles, in the order of [`ANSI`](super::schemes::ANSI) and
/// [`DIRECT`](super::schemes::DIRECT).
const NORMAL: [&str; 8] = [
    "terminal_normal_black",
    "terminal_normal_red",
    "terminal_normal_green",
    "terminal_normal_yellow",
    "terminal_normal_blue",
    "terminal_normal_magenta",
    "terminal_normal_cyan",
    "terminal_normal_white",
];
const BRIGHT: [&str; 8] = [
    "terminal_bright_black",
    "terminal_bright_red",
    "terminal_bright_green",
    "terminal_bright_yellow",
    "terminal_bright_blue",
    "terminal_bright_magenta",
    "terminal_bright_cyan",
    "terminal_bright_white",
];
const DIRECT: [&str; 6] = [
    "terminal_foreground",
    "terminal_background",
    "terminal_cursor",
    "terminal_cursor_text",
    "terminal_selection_fg",
    "terminal_selection_bg",
];

/// The hues of the terminal's six colours, red, green, yellow, blue,
/// magenta and cyan, in ANSI's order, for a scheme without them, in HSL's
/// degrees: tonish's own, near the sRGB primaries, with blue toward cyan,
/// where pure blue reads badly on a dark terminal.
const HUES: [f64; 6] = [0.0, 120.0, 50.0, 220.0, 300.0, 180.0];

/// How far a bright colour's HSL lightness is from its normal one, where a
/// palette has normal colours alone: Noctalia's step in HCT's tone
/// (`kAnsiBrightToneStep`), taken over into HSL.
const BRIGHT_STEP: f64 = 0.12;

/// The contrast text needs against its background, and a line, as WCAG
/// has them.
const TEXT: f64 = 4.5;
const LINE: f64 = 3.0;

/// Every role of `side`, which is a dark side where `dark`.
pub fn expand(side: &Palette, dark: bool) -> Roles {
    let mut roles = material(side, dark);
    terminal(&mut roles, side, dark);
    roles
}

fn material(side: &Palette, dark: bool) -> Roles {
    let k = &side.keys;
    let surface = k.surface;
    let container = |accent: Rgba| interpolate(surface, accent, 0.30);
    let fixed = |base: Rgba| {
        let (h, s, _) = hsl(base);
        let (light, dim) = if dark { (0.85, 0.75) } else { (0.40, 0.30) };
        (
            from_hsl(h, s.max(0.70), light),
            from_hsl(h, s.max(0.65), dim),
        )
    };
    // The text on a fixed colour: a dark one of its hue on a dark side, a
    // light one on a light side, at least as readable as text must be.
    let on_fixed = |base: Rgba, on: Rgba, variant: bool| {
        let (h, _, _) = hsl(base);
        let l = match (dark, variant) {
            (true, false) => 0.15,
            (true, true) => 0.20,
            (false, false) => 0.90,
            (false, true) => 0.85,
        };
        ensure_contrast(from_hsl(h, 0.15, l), on, TEXT)
    };

    let mut r = Roles(BTreeMap::new());
    r.set("source_color", k.primary);
    for (name, accent, on) in [
        ("primary", k.primary, k.on_primary),
        ("secondary", k.secondary, k.on_secondary),
        ("tertiary", k.tertiary, k.on_tertiary),
    ] {
        let roles = accent_roles(name);
        let box_ = container(accent);
        let (light, dim) = fixed(accent);
        r.set(roles[0], accent);
        r.set(roles[1], on);
        r.set(roles[2], box_);
        r.set(roles[3], ensure_contrast(accent, box_, TEXT));
        r.set(roles[4], light);
        r.set(roles[5], dim);
        r.set(roles[6], on_fixed(accent, light, false));
        r.set(roles[7], on_fixed(accent, dim, true));
    }
    let error_container = container(k.error);
    r.set("error", k.error);
    r.set("on_error", k.on_error);
    r.set("error_container", error_container);
    r.set(
        "on_error_container",
        ensure_contrast(k.error, error_container, TEXT),
    );

    let (sh, ss, sl) = hsl(surface);
    let raised = k.surface_container;
    let (ch, cs, cl) = hsl(raised);
    r.set("surface", surface);
    r.set("on_surface", k.on_surface);
    // A fixed palette has no surface_variant of Material's: Noctalia's
    // templates take its container for it.
    r.set("surface_variant", raised);
    r.set("on_surface_variant", k.on_surface_variant);
    let (dim, bright, high, highest) = if dark {
        (
            from_hsl(sh, ss, (sl - 0.04).max(0.02)),
            from_hsl(ch, cs, (cl + 0.12).min(0.50)),
            from_hsl(ch, cs, (cl + 0.04).min(0.40)),
            from_hsl(ch, cs, (cl + 0.08).min(0.45)),
        )
    } else {
        (
            from_hsl(ch, cs, (cl - 0.12).max(0.50)),
            from_hsl(sh, ss, (sl + 0.03).min(0.98)),
            from_hsl(ch, cs, (cl - 0.04).max(0.60)),
            from_hsl(ch, cs, (cl - 0.08).max(0.55)),
        )
    };
    r.set("surface_dim", dim);
    r.set("surface_bright", bright);
    r.set(
        "surface_container_lowest",
        interpolate(surface, raised, 0.2),
    );
    r.set("surface_container_low", interpolate(surface, raised, 0.5));
    r.set("surface_container", raised);
    r.set("surface_container_high", high);
    r.set("surface_container_highest", highest);
    r.set("surface_tint", k.primary);
    // The palette's outline is the faint one, and the outline proper is it
    // made to stand out as a line.
    r.set("outline", ensure_contrast(k.outline_variant, surface, LINE));
    r.set("outline_variant", k.outline_variant);
    r.set("shadow", k.shadow);
    r.set("hover", k.hover);
    r.set("on_hover", k.on_hover);
    r.set("scrim", Rgba::from_rgb(0, 0, 0, 1.0));
    let (ph, ps, _) = hsl(k.primary);
    let (inverse, inverse_on, inverse_primary) = if dark {
        (0.90, 0.15, 0.40)
    } else {
        (0.15, 0.90, 0.70)
    };
    r.set("inverse_surface", from_hsl(sh, 0.08, inverse));
    r.set("inverse_on_surface", from_hsl(sh, 0.05, inverse_on));
    r.set(
        "inverse_primary",
        from_hsl(ph, (ps * 0.8).max(0.5), inverse_primary),
    );
    r.set("background", surface);
    r.set("on_background", k.on_surface);
    r
}

/// An accent's eight roles: itself, its text, its container and the text
/// on that, its fixed colour and its dimmer one, and the text on each.
fn accent_roles(name: &str) -> [&'static str; 8] {
    match name {
        "primary" => [
            "primary",
            "on_primary",
            "primary_container",
            "on_primary_container",
            "primary_fixed",
            "primary_fixed_dim",
            "on_primary_fixed",
            "on_primary_fixed_variant",
        ],
        "secondary" => [
            "secondary",
            "on_secondary",
            "secondary_container",
            "on_secondary_container",
            "secondary_fixed",
            "secondary_fixed_dim",
            "on_secondary_fixed",
            "on_secondary_fixed_variant",
        ],
        _ => [
            "tertiary",
            "on_tertiary",
            "tertiary_container",
            "on_tertiary_container",
            "tertiary_fixed",
            "tertiary_fixed_dim",
            "on_tertiary_fixed",
            "on_tertiary_fixed_variant",
        ],
    }
}

/// The terminal's colours: the palette's own, and for those it leaves out,
/// the direct colours and black and white as Noctalia makes them, the
/// bright colours a step from the normal ones, and the hues of a palette
/// without any from [`HUES`].
fn terminal(r: &mut Roles, side: &Palette, dark: bool) {
    let role = |r: &Roles, name: &str| r.get(name).expect("the Material roles are set first");
    let t = &side.terminal;
    let foreground = role(r, "on_surface");
    let background = role(r, "background");
    let made = [
        foreground,
        background,
        foreground,
        background,
        role(r, "on_surface_variant"),
        role(r, "surface_variant"),
    ];
    for ((name, own), made) in DIRECT.iter().zip(t.direct).zip(made) {
        r.set(name, own.unwrap_or(made));
    }
    let behind = role(r, "terminal_background");
    let (_, ps, pl) = hsl(role(r, "primary"));
    for (i, own) in t.normal.iter().enumerate() {
        let normal = own.unwrap_or_else(|| match i {
            0 => role(r, "surface_variant"),
            7 => role(r, "on_surface_variant"),
            _ => ensure_contrast(from_hsl(HUES[i - 1], ps, pl), behind, TEXT),
        });
        let bright = t.bright[i].unwrap_or_else(|| match (own, i) {
            (None, 0) => role(r, "outline"),
            (None, 7) => foreground,
            _ => {
                let (h, s, l) = hsl(normal);
                let l = if dark {
                    l + BRIGHT_STEP
                } else {
                    l - BRIGHT_STEP
                };
                ensure_contrast(from_hsl(h, s, l.clamp(0.0, 1.0)), behind, TEXT)
            }
        });
        r.set(NORMAL[i], normal);
        r.set(BRIGHT[i], bright);
    }
}

// ── Colour ───────────────────────────────────────────────────────────────────

/// `t` of the way from `a` to `b`, truncated as Noctalia's
/// `interpolateColor` does, not rounded as [`Rgba::mix`] is, so that a
/// container comes out as Noctalia's.
fn interpolate(a: Rgba, b: Rgba, t: f64) -> Rgba {
    let m = |x: u8, y: u8| (f64::from(x) + (f64::from(y) - f64::from(x)) * t) as u8;
    Rgba::from_rgb(m(a.r, b.r), m(a.g, b.g), m(a.b, b.b), 1.0)
}

/// Hue in degrees, saturation and lightness from 0 to 1, in `f64` as
/// Noctalia has them, rather than through the settings' mixer's `f32`
/// HSV, whose rounding would move a colour a step from Noctalia's.
fn hsl(c: Rgba) -> (f64, f64, f64) {
    let [r, g, b] = [c.r, c.g, c.b].map(|v| f64::from(v) / 255.0);
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    let d = max - min;
    let l = (max + min) / 2.0;
    if d == 0.0 {
        return (0.0, 0.0, l);
    }
    let s = if l != 0.0 && l != 1.0 {
        d / (1.0 - (2.0 * l - 1.0).abs())
    } else {
        0.0
    };
    let h = if max == r {
        60.0 * ((g - b) / d).rem_euclid(6.0)
    } else if max == g {
        60.0 * ((b - r) / d + 2.0)
    } else {
        60.0 * ((r - g) / d + 4.0)
    };
    (h, s, l)
}

fn from_hsl(h: f64, s: f64, l: f64) -> Rgba {
    let byte = |v: f64| (v * 255.0).round().clamp(0.0, 255.0) as u8;
    if s == 0.0 {
        let v = byte(l);
        return Rgba::from_rgb(v, v, v, 1.0);
    }
    let q = if l < 0.5 {
        l * (1.0 + s)
    } else {
        l + s - l * s
    };
    let p = 2.0 * l - q;
    let channel = |t: f64| {
        let t = if t < 0.0 {
            t + 1.0
        } else if t > 1.0 {
            t - 1.0
        } else {
            t
        };
        if t < 1.0 / 6.0 {
            p + (q - p) * 6.0 * t
        } else if t < 0.5 {
            q
        } else if t < 2.0 / 3.0 {
            p + (q - p) * (2.0 / 3.0 - t) * 6.0
        } else {
            p
        }
    };
    let h = h / 360.0;
    Rgba::from_rgb(
        byte(channel(h + 1.0 / 3.0)),
        byte(channel(h)),
        byte(channel(h - 1.0 / 3.0)),
        1.0,
    )
}

fn linear(channel: u8) -> f64 {
    let c = f64::from(channel) / 255.0;
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

fn gamma(c: f64) -> f64 {
    if c <= 0.003_130_8 {
        c * 12.92
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    }
}

fn luminance(c: Rgba) -> f64 {
    0.2126 * linear(c.r) + 0.7152 * linear(c.g) + 0.0722 * linear(c.b)
}

/// WCAG's contrast ratio, from 1 to 21.
pub fn contrast(a: Rgba, b: Rgba) -> f64 {
    let (la, lb) = (luminance(a), luminance(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

fn is_dark(c: Rgba) -> bool {
    luminance(c) < 0.179
}

/// OKLCH: lightness from 0 to 1, chroma, and hue in radians.
#[derive(Clone, Copy)]
struct Oklch {
    l: f64,
    c: f64,
    h: f64,
}

fn oklch(c: Rgba) -> Oklch {
    let (r, g, b) = (linear(c.r), linear(c.g), linear(c.b));
    let l = (0.412_221_470_8 * r + 0.536_332_536_3 * g + 0.051_445_992_9 * b).cbrt();
    let m = (0.211_903_498_2 * r + 0.680_699_545_1 * g + 0.107_396_956_6 * b).cbrt();
    let s = (0.088_302_461_9 * r + 0.281_718_837_6 * g + 0.629_978_700_5 * b).cbrt();
    let lightness = 0.210_454_255_3 * l + 0.793_617_785_0 * m - 0.004_072_046_8 * s;
    let a = 1.977_998_495_1 * l - 2.428_592_205_0 * m + 0.450_593_709_9 * s;
    let b = 0.025_904_037_1 * l + 0.782_771_766_2 * m - 0.808_675_766_0 * s;
    Oklch {
        l: lightness,
        c: a.hypot(b),
        h: b.atan2(a),
    }
}

/// Linear sRGB, which may lie outside 0 to 1.
fn linear_rgb(c: Oklch) -> [f64; 3] {
    let (a, b) = (c.c * c.h.cos(), c.c * c.h.sin());
    let l = (c.l + 0.396_337_777_4 * a + 0.215_803_757_3 * b).powi(3);
    let m = (c.l - 0.105_561_345_8 * a - 0.063_854_172_8 * b).powi(3);
    let s = (c.l - 0.089_484_177_5 * a - 1.291_485_548_0 * b).powi(3);
    [
        4.076_741_662_1 * l - 3.307_711_591_3 * m + 0.230_969_929_2 * s,
        -1.268_438_004_6 * l + 2.609_757_401_1 * m - 0.341_319_396_5 * s,
        -0.004_196_086_3 * l - 0.703_418_614_7 * m + 1.707_614_701_0 * s,
    ]
}

fn in_gamut(rgb: [f64; 3]) -> bool {
    const TOLERANCE: f64 = 1e-7;
    rgb.iter()
        .all(|&c| (-TOLERANCE..=1.0 + TOLERANCE).contains(&c))
}

fn srgb(rgb: [f64; 3]) -> Rgba {
    let byte = |c: f64| (gamma(c).clamp(0.0, 1.0) * 255.0).round() as u8;
    Rgba::from_rgb(byte(rgb[0]), byte(rgb[1]), byte(rgb[2]), 1.0)
}

/// `c` in sRGB, its chroma lowered as far as it must be to get there.
fn gamut_map(mut c: Oklch) -> Rgba {
    let rgb = linear_rgb(c);
    if in_gamut(rgb) {
        return srgb(rgb);
    }
    let (mut low, mut high) = (0.0, c.c);
    c.c = 0.0;
    let mut best = linear_rgb(c);
    for _ in 0..20 {
        c.c = (low + high) / 2.0;
        let candidate = linear_rgb(c);
        if in_gamut(candidate) {
            low = c.c;
            best = candidate;
        } else {
            high = c.c;
        }
    }
    srgb(best)
}

/// `fg`, or the nearest colour of its hue and chroma whose contrast against
/// `bg` reaches `min`: lighter on a dark background, darker on a light one,
/// found by halving its OKLCH lightness, or the other way where that way
/// can't reach it.
pub fn ensure_contrast(fg: Rgba, bg: Rgba, min: f64) -> Rgba {
    if contrast(fg, bg) >= min {
        return fg;
    }
    let source = oklch(fg);
    let lighten = is_dark(bg);
    let at = |l: f64| gamut_map(Oklch { l, ..source });
    let preferred = at(if lighten { 1.0 } else { 0.0 });
    let reached = contrast(preferred, bg);
    if reached < min {
        let opposite = at(if lighten { 0.0 } else { 1.0 });
        return if contrast(opposite, bg) > reached {
            opposite
        } else {
            preferred
        };
    }
    let (mut low, mut high) = if lighten {
        (source.l, 1.0)
    } else {
        (0.0, source.l)
    };
    let mut best = preferred;
    for _ in 0..20 {
        let l = (low + high) / 2.0;
        let test = at(l);
        let enough = contrast(test, bg) >= min;
        if enough {
            best = test;
        }
        if enough == lighten {
            high = l;
        } else {
            low = l;
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::theme::schemes::{self, Scheme, TONISH};

    /// Noctalia's names for the roles its templates take: Material's,
    /// hover, and the terminal's.
    const EVERY_ROLE: [&str; 74] = [
        "background",
        "error",
        "error_container",
        "hover",
        "inverse_on_surface",
        "inverse_primary",
        "inverse_surface",
        "on_background",
        "on_error",
        "on_error_container",
        "on_hover",
        "on_primary",
        "on_primary_container",
        "on_primary_fixed",
        "on_primary_fixed_variant",
        "on_secondary",
        "on_secondary_container",
        "on_secondary_fixed",
        "on_secondary_fixed_variant",
        "on_surface",
        "on_surface_variant",
        "on_tertiary",
        "on_tertiary_container",
        "on_tertiary_fixed",
        "on_tertiary_fixed_variant",
        "outline",
        "outline_variant",
        "primary",
        "primary_container",
        "primary_fixed",
        "primary_fixed_dim",
        "scrim",
        "secondary",
        "secondary_container",
        "secondary_fixed",
        "secondary_fixed_dim",
        "shadow",
        "source_color",
        "surface",
        "surface_bright",
        "surface_container",
        "surface_container_high",
        "surface_container_highest",
        "surface_container_low",
        "surface_container_lowest",
        "surface_dim",
        "surface_tint",
        "surface_variant",
        "terminal_background",
        "terminal_bright_black",
        "terminal_bright_blue",
        "terminal_bright_cyan",
        "terminal_bright_green",
        "terminal_bright_magenta",
        "terminal_bright_red",
        "terminal_bright_white",
        "terminal_bright_yellow",
        "terminal_cursor",
        "terminal_cursor_text",
        "terminal_foreground",
        "terminal_normal_black",
        "terminal_normal_blue",
        "terminal_normal_cyan",
        "terminal_normal_green",
        "terminal_normal_magenta",
        "terminal_normal_red",
        "terminal_normal_white",
        "terminal_normal_yellow",
        "terminal_selection_bg",
        "terminal_selection_fg",
        "tertiary",
        "tertiary_container",
        "tertiary_fixed",
        "tertiary_fixed_dim",
    ];

    /// Both sides of every scheme tonish has on every machine, each grown,
    /// with which it is.
    fn every_side() -> Vec<(String, Roles)> {
        let sides = |s: &Scheme| {
            [
                (format!("{} dark", s.name), expand(&s.dark, true)),
                (format!("{} light", s.name), expand(&s.light, false)),
            ]
        };
        schemes::read_in(&[]).iter().flat_map(sides).collect()
    }

    fn get(r: &Roles, name: &str) -> Rgba {
        r.get(name).unwrap_or_else(|| panic!("no {name}"))
    }

    #[test]
    fn every_side_of_every_bundled_scheme_names_every_role() {
        let sides = every_side();
        assert!(sides.len() >= 2 * 10, "{}", sides.len());
        for (side, roles) in sides {
            assert_eq!(roles.names().collect::<Vec<_>>(), EVERY_ROLE, "{side}");
        }
    }

    /// And the outline stands out from the surface as a line must, but
    /// where no colour of its hue and chroma can.
    #[test]
    fn container_text_reads_at_four_and_a_half_to_one() {
        for (side, r) in every_side() {
            for accent in ["primary", "secondary", "tertiary", "error"] {
                let on = get(&r, &format!("on_{accent}_container"));
                let container = get(&r, &format!("{accent}_container"));
                let ratio = contrast(on, container);
                assert!(ratio >= TEXT, "{side}: {accent} at {ratio:.2}");
            }
            let line = contrast(get(&r, "outline"), get(&r, "surface"));
            assert!(line >= LINE, "{side}: the outline at {line:.2}");
        }
    }

    /// A side of tonish's own scheme with the terminal colours of
    /// `normal` alone, as the bundled palettes have them.
    fn with_normal(dark: bool, normal: [u32; 8]) -> Palette {
        let scheme = schemes::named(TONISH);
        let mut side = if dark { scheme.dark } else { scheme.light };
        let rgb = |h: u32| Rgba::from_rgb((h >> 16) as u8, (h >> 8) as u8, h as u8, 1.0);
        side.terminal.normal = normal.map(|h| Some(rgb(h)));
        side
    }

    /// And darker ones on a light side, each still readable against the
    /// terminal's background.
    #[test]
    fn a_palette_without_bright_colours_gets_lighter_ones_on_a_dark_side() {
        let normal = [
            0x3b4252, 0xbf616a, 0xa3be8c, 0xebcb8b, 0x81a1c1, 0xb48ead, 0x88c0d0, 0xe5e9f0,
        ];
        for dark in [true, false] {
            let r = expand(&with_normal(dark, normal), dark);
            let behind = get(&r, "terminal_background");
            for (n, b) in NORMAL.iter().zip(BRIGHT) {
                let (normal, bright) = (get(&r, n), get(&r, b));
                let (lighter, darker) =
                    (hsl(bright).2 > hsl(normal).2, hsl(bright).2 < hsl(normal).2);
                assert!(if dark { lighter } else { darker }, "{b} on dark {dark}");
                let ratio = contrast(bright, behind);
                assert!(ratio >= TEXT, "{b} on dark {dark} at {ratio:.2}");
            }
        }
    }

    /// Its six colours at their hues, each readable against the
    /// terminal's background, with black and white its dimmer surface and
    /// text.
    #[test]
    fn the_own_scheme_gets_eight_readable_terminal_colours() {
        let scheme = schemes::named(TONISH);
        for (dark, side) in [(true, &scheme.dark), (false, &scheme.light)] {
            assert_eq!(
                side.terminal,
                schemes::Terminal::default(),
                "none of its own"
            );
            let r = expand(side, dark);
            let behind = get(&r, "terminal_background");
            assert_eq!(behind, side.keys.surface);
            assert_eq!(get(&r, "terminal_foreground"), side.keys.on_surface);
            let colours: Vec<Rgba> = NORMAL[1..7].iter().map(|n| get(&r, n)).collect();
            for (c, name) in colours.iter().zip(&NORMAL[1..7]) {
                let ratio = contrast(*c, behind);
                assert!(ratio >= TEXT, "{name} on dark {dark} at {ratio:.2}");
            }
            for (i, a) in colours.iter().enumerate() {
                assert!(!colours[i + 1..].contains(a), "{} twice", NORMAL[i + 1]);
            }
            let (h, _, _) = hsl(get(&r, "terminal_normal_green"));
            assert!((h - 120.0).abs() < 30.0, "green at {h:.0}°");
            assert_eq!(get(&r, NORMAL[0]), get(&r, "surface_variant"));
            assert_eq!(get(&r, NORMAL[7]), get(&r, "on_surface_variant"));
        }
    }

    /// gta-vi's dark side, the user's palette: every terminal colour it
    /// names comes out as it is.
    #[test]
    fn a_file_s_own_terminal_colours_are_kept() {
        let file = json!({
            "dark": {
                "mPrimary": "#9998b3",
                "mSurface": "#1c1c21",
                "mOnSurface": "#f2f2f3",
                "mSurfaceVariant": "#26262c",
                "terminal": {
                    "background": "#1c1c21",
                    "foreground": "#f2f2f3",
                    "cursor": "#f2f2f3",
                    "cursorText": "#1c1c21",
                    "selectionBg": "#26262c",
                    "selectionFg": "#b0b0b5",
                    "normal": {
                        "black": "#26262c", "blue": "#9a8fa3", "cyan": "#bbb8c7",
                        "green": "#9998b3", "magenta": "#b6b6c9", "red": "#fd4663",
                        "white": "#f2f2f3", "yellow": "#938da5",
                    },
                    "bright": {
                        "black": "#66676e", "blue": "#9a8fa3", "cyan": "#bbb8c7",
                        "green": "#9998b3", "magenta": "#b6b6c9", "red": "#fd4663",
                        "white": "#f2f2f3", "yellow": "#938da5",
                    },
                },
            },
        });
        let r = expand(&schemes::side(&file, "dark", false), true);
        let hex = |name: &str| {
            let c = get(&r, name);
            format!("#{:02x}{:02x}{:02x}", c.r, c.g, c.b)
        };
        let terminal = &file["dark"]["terminal"];
        for (i, colour) in schemes::ANSI.iter().enumerate() {
            assert_eq!(hex(NORMAL[i]), terminal["normal"][colour], "{colour}");
            assert_eq!(
                hex(BRIGHT[i]),
                terminal["bright"][colour],
                "bright {colour}"
            );
        }
        for (role, key) in DIRECT.iter().zip(schemes::DIRECT.map(|(_, v1)| v1)) {
            assert_eq!(hex(role), terminal[key], "{key}");
        }
    }
}
