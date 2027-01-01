//! A side of a scheme grown into every colour role the other apps'
//! templates name: Material's names, such as `primary_container` and
//! `surface_container_high`, which every template takes, `hover`, and the
//! terminal's.
//!
//! tonish makes them by rules of its own, in OKLCH, where a step in
//! lightness looks the same size in every hue. The palette's own colours
//! pass through as they are; the rest are made from them: a container
//! mixes its accent into the surface, a fixed colour sets the accent's hue
//! at a lightness of its own, the surfaces climb in steps toward the text,
//! and every text role is made readable on its background, by WCAG 2's
//! contrast. The terminal's colours that a palette leaves out are made the
//! same way, at hues of tonish's own.
//!
//! Outside the terminal, its colours have text twins, `text_…`, which the
//! editors' code, the warnings and the changes take, and warning and
//! success have roles of their own, in the terminal's yellow and green.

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

/// Each terminal colour and its text twin, the colour as the other apps'
/// text takes it.
const TEXT_TWINS: [(&str, &str); 17] = [
    ("terminal_foreground", "text_foreground"),
    ("terminal_normal_black", "text_normal_black"),
    ("terminal_normal_red", "text_normal_red"),
    ("terminal_normal_green", "text_normal_green"),
    ("terminal_normal_yellow", "text_normal_yellow"),
    ("terminal_normal_blue", "text_normal_blue"),
    ("terminal_normal_magenta", "text_normal_magenta"),
    ("terminal_normal_cyan", "text_normal_cyan"),
    ("terminal_normal_white", "text_normal_white"),
    ("terminal_bright_black", "text_bright_black"),
    ("terminal_bright_red", "text_bright_red"),
    ("terminal_bright_green", "text_bright_green"),
    ("terminal_bright_yellow", "text_bright_yellow"),
    ("terminal_bright_blue", "text_bright_blue"),
    ("terminal_bright_magenta", "text_bright_magenta"),
    ("terminal_bright_cyan", "text_bright_cyan"),
    ("terminal_bright_white", "text_bright_white"),
];

/// Each accent's roles: itself, its text, its container and the text on
/// that, its fixed colour and its dimmer one, and the text on each.
const ACCENTS: [[&str; 8]; 3] = [
    [
        "primary",
        "on_primary",
        "primary_container",
        "on_primary_container",
        "primary_fixed",
        "primary_fixed_dim",
        "on_primary_fixed",
        "on_primary_fixed_variant",
    ],
    [
        "secondary",
        "on_secondary",
        "secondary_container",
        "on_secondary_container",
        "secondary_fixed",
        "secondary_fixed_dim",
        "on_secondary_fixed",
        "on_secondary_fixed_variant",
    ],
    [
        "tertiary",
        "on_tertiary",
        "tertiary_container",
        "on_tertiary_container",
        "tertiary_fixed",
        "tertiary_fixed_dim",
        "on_tertiary_fixed",
        "on_tertiary_fixed_variant",
    ],
];

/// The hues of the terminal's six colours, red, green, yellow, blue,
/// magenta and cyan, in ANSI's order, for a scheme without them, in
/// OKLCH's degrees: those of the sRGB primaries and their mixes, with
/// yellow toward orange and blue toward cyan, where pure blue reads badly
/// on a dark terminal.
const HUES: [f64; 6] = [29.0, 142.0, 94.0, 262.0, 328.0, 195.0];

/// How far a bright terminal colour's OKLCH lightness is from its normal
/// one, where a palette has normal colours alone: lighter on a dark side,
/// darker on a light one.
const BRIGHT_STEP: f64 = 0.08;

/// How much of its accent a container is, mixed into the surface in OKLab.
const CONTAINER: f64 = 0.28;

/// The least OKLCH chroma of a colour made from a hue, a fixed colour or
/// a terminal colour, so that a muted accent still shows its hue there.
const CHROMA: f64 = 0.10;

/// Below this OKLCH chroma an accent has no hue to speak of, and a colour
/// made from it stays grey rather than take the hue its rounding leaves.
const GREY: f64 = 0.02;

/// The OKLCH lightness a ladder rung may reach, short of black and white,
/// which would no longer show the surface's hue.
const LADDER: (f64, f64) = (0.04, 0.96);

/// The contrast text needs against its background, and a line, as WCAG 2
/// has them (<https://www.w3.org/TR/WCAG21/#contrast-minimum>,
/// <https://www.w3.org/TR/WCAG21/#non-text-contrast>).
const TEXT: f64 = 4.5;
const LINE: f64 = 3.0;

/// Every role of `side`, which is a dark side where `dark`.
pub fn expand(side: &Palette, dark: bool) -> Roles {
    let mut roles = material(side, dark);
    terminal(&mut roles, side, dark);
    text_twins(&mut roles);
    warning_and_success(&mut roles);
    roles
}

/// `name`, which the steps before have set.
fn role(r: &Roles, name: &str) -> Rgba {
    r.get(name)
        .expect("each step sets the roles the next reads")
}

fn material(side: &Palette, dark: bool) -> Roles {
    let k = &side.keys;
    let mut r = Roles(BTreeMap::new());
    for (name, own) in [
        ("on_primary", k.on_primary),
        ("on_secondary", k.on_secondary),
        ("on_tertiary", k.on_tertiary),
        ("error", k.error),
        ("on_error", k.on_error),
        ("surface", k.surface),
        ("on_surface", k.on_surface),
        ("surface_container", k.surface_container),
        ("on_surface_variant", k.on_surface_variant),
        ("outline_variant", k.outline_variant),
        ("shadow", k.shadow),
        ("hover", k.hover),
        ("on_hover", k.on_hover),
        ("source_color", k.primary),
        ("surface_tint", k.primary),
        ("background", k.surface),
        ("on_background", k.on_surface),
        // A palette has no surface variant of Material's, and its container
        // is the surface that sets content apart, as the variant does.
        ("surface_variant", k.surface_container),
    ] {
        r.set(name, own);
    }

    for (names, accent) in ACCENTS.iter().zip([k.primary, k.secondary, k.tertiary]) {
        r.set(names[0], accent);
        let (made, on) = container(accent, k.surface);
        r.set(names[2], made);
        r.set(names[3], on);
        let [fixed, dim, on_fixed, on_dim] = fixed(accent, dark);
        r.set(names[4], fixed);
        r.set(names[5], dim);
        r.set(names[6], on_fixed);
        r.set(names[7], on_dim);
    }
    let (made, on) = container(k.error, k.surface);
    r.set("error_container", made);
    r.set("on_error_container", on);

    // The ladder climbs toward the text on either side, so that a higher
    // surface stands nearer the text, in steps of the palette's own from
    // its surface to its container.
    let surface = oklch(k.surface).l;
    let raised = oklch(k.surface_container);
    let toward = if oklch(k.on_surface).l >= surface {
        1.0
    } else {
        -1.0
    };
    let step = (raised.l - surface).abs() * toward;
    let rung = |steps: f64| {
        let l = (surface + steps * step).clamp(LADDER.0, LADDER.1);
        gamut_map(Oklch { l, ..raised })
    };
    for (name, steps) in [
        ("surface_dim", -1.0),
        ("surface_container_lowest", 0.25),
        ("surface_container_low", 0.5),
        ("surface_container_high", 1.4),
        ("surface_container_highest", 1.8),
        ("surface_bright", 2.2),
    ] {
        r.set(name, rung(steps));
    }

    // The palette's outline is the faint one, and the outline proper is it
    // made to stand out as a line.
    r.set(
        "outline",
        ensure_contrast(k.outline_variant, k.surface, LINE),
    );
    r.set("scrim", Rgba::from_rgb(0, 0, 0, 1.0));

    let (inverse, inverse_on, inverse_primary) = if dark {
        (0.90, 0.20, 0.42)
    } else {
        (0.22, 0.93, 0.78)
    };
    let s = oklch(k.surface);
    r.set("inverse_surface", gamut_map(Oklch { l: inverse, ..s }));
    r.set(
        "inverse_on_surface",
        gamut_map(Oklch { l: inverse_on, ..s }),
    );
    let p = oklch(k.primary);
    r.set(
        "inverse_primary",
        gamut_map(Oklch {
            l: inverse_primary,
            ..p
        }),
    );
    r
}

/// `accent`'s container on `surface`, and the text on it, in the accent's
/// hue.
fn container(accent: Rgba, surface: Rgba) -> (Rgba, Rgba) {
    let made = mix(surface, accent, CONTAINER);
    (made, ensure_contrast(accent, made, TEXT))
}

/// An accent's fixed colour and its dimmer one, the same on either side
/// of a scheme in Material's own, here light on a dark side and dark on a
/// light one, and the text on each.
fn fixed(accent: Rgba, dark: bool) -> [Rgba; 4] {
    let a = oklch(accent);
    let chroma = if a.c < GREY { a.c } else { a.c.max(CHROMA) };
    let (light, dim, text) = if dark {
        (0.86, 0.76, 0.18)
    } else {
        (0.42, 0.34, 0.95)
    };
    let at = |l: f64, c: f64| gamut_map(Oklch { l, c, h: a.h });
    let (light, dim) = (at(light, chroma), at(dim, chroma));
    // Tinted with the hue, but as faintly as text on a surface is.
    let text = at(text, chroma.min(0.04));
    [
        light,
        dim,
        ensure_contrast(text, light, TEXT),
        ensure_contrast(text, dim, TEXT),
    ]
}

/// The terminal's colours: the palette's own, and for those it leaves out,
/// the direct colours and black and white from the surface and its text,
/// the six others at [`HUES`] in the primary's lightness, and the bright
/// colours [`BRIGHT_STEP`] from the normal ones, each readable on the
/// terminal's background.
fn terminal(r: &mut Roles, side: &Palette, dark: bool) {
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
    let primary = oklch(role(r, "primary"));
    let hued = |degrees: f64| {
        let c = Oklch {
            l: primary.l,
            c: primary.c.max(CHROMA),
            h: degrees.to_radians(),
        };
        ensure_contrast(gamut_map(c), behind, TEXT)
    };
    for (i, own) in t.normal.iter().enumerate() {
        let normal = own.unwrap_or_else(|| match i {
            0 => role(r, "surface_variant"),
            7 => role(r, "on_surface_variant"),
            _ => hued(HUES[i - 1]),
        });
        let bright = t.bright[i].unwrap_or_else(|| match (own, i) {
            (None, 0) => role(r, "outline"),
            (None, 7) => foreground,
            _ => {
                let c = oklch(normal);
                let step = if dark { BRIGHT_STEP } else { -BRIGHT_STEP };
                let l = (c.l + step).clamp(0.0, 1.0);
                ensure_contrast(gamut_map(Oklch { l, ..c }), behind, TEXT)
            }
        });
        r.set(NORMAL[i], normal);
        r.set(BRIGHT[i], bright);
    }
}

/// Each terminal colour's text twin: the colour raised to [`TEXT`] on the
/// surface, which the editors draw their code on, by its OKLCH lightness
/// alone, so that its hue stays. A scheme's terminal colours are a palette
/// for its terminal's background, and may be too faint as text on its
/// surface, as skwd-wall's light yellow and cyan are, at 1.2:1. The
/// terminal itself keeps them as they are.
fn text_twins(r: &mut Roles) {
    let surface = role(r, "surface");
    for (terminal, twin) in TEXT_TWINS {
        r.set(twin, ensure_contrast(role(r, terminal), surface, TEXT));
    }
}

/// Warning and success in the terminal's yellow and green, the colours
/// desktops give them, rather than in an accent, whose hue is whatever the
/// scheme's is: each as a fill, the terminal's own colour, with the text on
/// it, and warning's container. Their text on the surface is the colour's
/// text twin.
fn warning_and_success(r: &mut Roles) {
    let (surface, text) = (role(r, "surface"), role(r, "on_surface"));
    let on = |fill: Rgba| {
        let better = if contrast(surface, fill) >= contrast(text, fill) {
            surface
        } else {
            text
        };
        ensure_contrast(better, fill, TEXT)
    };
    let (yellow, green) = (
        role(r, "terminal_normal_yellow"),
        role(r, "terminal_normal_green"),
    );
    r.set("warning", yellow);
    r.set("on_warning", on(yellow));
    let (made, on_made) = container(yellow, surface);
    r.set("warning_container", made);
    r.set("on_warning_container", on_made);
    r.set("success", green);
    r.set("on_success", on(green));
}

// ── Colour ───────────────────────────────────────────────────────────────────

/// sRGB's transfer function and its inverse, from IEC 61966-2-1, with the
/// thresholds WCAG 2's relative luminance takes.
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

/// WCAG 2's relative luminance
/// (<https://www.w3.org/TR/WCAG21/#dfn-relative-luminance>).
fn luminance(c: Rgba) -> f64 {
    0.2126 * linear(c.r) + 0.7152 * linear(c.g) + 0.0722 * linear(c.b)
}

/// WCAG 2's contrast ratio, from 1 to 21
/// (<https://www.w3.org/TR/WCAG21/#dfn-contrast-ratio>).
pub(crate) fn contrast(a: Rgba, b: Rgba) -> f64 {
    let (la, lb) = (luminance(a), luminance(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

/// OKLCH: lightness from 0 to 1, chroma, and hue in radians.
#[derive(Clone, Copy)]
struct Oklch {
    l: f64,
    c: f64,
    h: f64,
}

/// OKLab's `a` and `b`, from [`Oklch`]'s chroma and hue.
fn ab(c: Oklch) -> (f64, f64) {
    (c.c * c.h.cos(), c.c * c.h.sin())
}

/// By Björn Ottosson's matrices
/// (<https://bottosson.github.io/posts/oklab/>).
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
    let (a, b) = ab(c);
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

/// `c` in sRGB, its chroma lowered as far as it must be to get there, so
/// that its lightness and hue stay.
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

/// The hues a colour turns toward as it is made warmer and cooler, in
/// OKLCH's degrees: orange, and the blue across the circle from it.
const WARM: f64 = 55.0;
const COOL: f64 = WARM + 180.0;

/// `c` moved in OKLCH, where a step looks the same size on a dark colour
/// and on a light one, as it doesn't in HSL: `lightness` and `chroma` added
/// to its own, as far as black, white and grey, and its hue turned
/// `warmth` degrees toward orange, or below 0 toward blue, and no further
/// than there. Its opacity stays.
pub fn moved(c: Rgba, lightness: f64, chroma: f64, warmth: f64) -> Rgba {
    let from = oklch(c);
    let pole = if warmth >= 0.0 { WARM } else { COOL };
    // The shorter way round to the pole, from -180 to 180 degrees.
    let away = (pole - from.h.to_degrees() + 180.0).rem_euclid(360.0) - 180.0;
    let turn = away.signum() * away.abs().min(warmth.abs());
    let to = gamut_map(Oklch {
        l: (from.l + lightness).clamp(0.0, 1.0),
        c: (from.c + chroma).max(0.0),
        h: from.h + turn.to_radians(),
    });
    Rgba { a: c.a, ..to }
}

/// `t` of the way from `from` to `to`, in OKLab, where a mix keeps the
/// lightness and the hue the eye expects between them.
fn mix(from: Rgba, to: Rgba, t: f64) -> Rgba {
    let (p, q) = (oklch(from), oklch(to));
    let ((pa, pb), (qa, qb)) = (ab(p), ab(q));
    let lerp = |x: f64, y: f64| x + (y - x) * t;
    let (a, b) = (lerp(pa, qa), lerp(pb, qb));
    gamut_map(Oklch {
        l: lerp(p.l, q.l),
        c: a.hypot(b),
        h: b.atan2(a),
    })
}

/// `fg`, or the colour of its hue and chroma nearest it in OKLCH lightness
/// whose contrast against `bg` reaches `min`: moved away from `bg`, on the
/// side of it `fg` is on, or across it where that side can't reach `min`.
/// Where neither can, whichever end has the more contrast.
fn ensure_contrast(fg: Rgba, bg: Rgba, min: f64) -> Rgba {
    if contrast(fg, bg) >= min {
        return fg;
    }
    let source = oklch(fg);
    let at = |l: f64| gamut_map(Oklch { l, ..source });
    let lighter = luminance(fg) >= luminance(bg);
    for end in [lighter, !lighter].map(|up| if up { 1.0 } else { 0.0 }) {
        let reached = at(end);
        if contrast(reached, bg) < min {
            continue;
        }
        // From `fg`'s lightness, where the contrast falls short, to the
        // end, where it is enough, the contrast crosses `min` once on the
        // way, as the luminance runs one way along it.
        let (mut short, mut enough, mut best) = (source.l, end, reached);
        for _ in 0..20 {
            let l = (short + enough) / 2.0;
            let test = at(l);
            if contrast(test, bg) >= min {
                (enough, best) = (l, test);
            } else {
                short = l;
            }
        }
        return best;
    }
    let (white, black) = (at(1.0), at(0.0));
    if contrast(white, bg) >= contrast(black, bg) {
        white
    } else {
        black
    }
}

/// skwd-wall's light side, a palette of the user's, whose terminal colours
/// are a dark terminal's: its yellow `#e1e0ff` and cyan `#f2e2ae` read at
/// 1.2:1 on its surface `#fff8ef`.
#[cfg(test)]
pub(super) fn faint_terminal() -> Palette {
    let file = serde_json::json!({
        "light": {
            "mError": "#ba1a1a", "mHover": "#54579f", "mOnError": "#ffffff",
            "mOnHover": "#ffffff", "mOnPrimary": "#ffffff", "mOnSecondary": "#ffffff",
            "mOnSurface": "#1e1b14", "mOnSurfaceVariant": "#4c4637",
            "mOnTertiary": "#ffffff", "mOutline": "#7d7765", "mPrimary": "#705d00",
            "mSecondary": "#695e34", "mShadow": "#000000", "mSurface": "#fff8ef",
            "mSurfaceVariant": "#f4ede1", "mTertiary": "#54579f",
            "terminal": {
                "background": "#fff8ef", "foreground": "#1e1b14",
                "cursor": "#1e1b14", "cursorText": "#fff8ef",
                "selectionBg": "#1e1b14", "selectionFg": "#fff8ef",
                "normal": {
                    "black": "#ffffff", "red": "#ba1a1a", "green": "#54579f",
                    "yellow": "#e1e0ff", "blue": "#705d00", "magenta": "#695e34",
                    "cyan": "#f2e2ae", "white": "#4c4637",
                },
                "bright": {
                    "black": "#7d7765", "red": "#ffdad6", "green": "#e1e0ff",
                    "yellow": "#c0c1ff", "blue": "#ffe173", "magenta": "#f2e2ae",
                    "cyan": "#d6c694", "white": "#1e1b14",
                },
            },
        },
    });
    super::schemes::side(&file, "light", true)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::theme::schemes::{self, Scheme, TONISH};

    /// Every role a template may name: Material's, hover, the terminal's,
    /// their text twins, and warning's and success's.
    const EVERY_ROLE: [&str; 97] = [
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
        "on_success",
        "on_surface",
        "on_surface_variant",
        "on_tertiary",
        "on_tertiary_container",
        "on_tertiary_fixed",
        "on_tertiary_fixed_variant",
        "on_warning",
        "on_warning_container",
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
        "success",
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
        "text_bright_black",
        "text_bright_blue",
        "text_bright_cyan",
        "text_bright_green",
        "text_bright_magenta",
        "text_bright_red",
        "text_bright_white",
        "text_bright_yellow",
        "text_foreground",
        "text_normal_black",
        "text_normal_blue",
        "text_normal_cyan",
        "text_normal_green",
        "text_normal_magenta",
        "text_normal_red",
        "text_normal_white",
        "text_normal_yellow",
        "warning",
        "warning_container",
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
        schemes::read_in(&[], None).iter().flat_map(sides).collect()
    }

    fn get(r: &Roles, name: &str) -> Rgba {
        r.get(name).unwrap_or_else(|| panic!("no {name}"))
    }

    /// `c`'s OKLCH hue in degrees, and its chroma.
    fn hue(c: Rgba) -> (f64, f64) {
        let c = oklch(c);
        (c.h.to_degrees().rem_euclid(360.0), c.c)
    }

    #[test]
    fn every_side_of_every_bundled_scheme_names_every_role() {
        let sides = every_side();
        assert!(sides.len() >= 2 * 10, "{}", sides.len());
        for (side, roles) in sides {
            assert_eq!(roles.names().collect::<Vec<_>>(), EVERY_ROLE, "{side}");
        }
    }

    #[test]
    fn container_text_reads_at_four_and_a_half_to_one() {
        for (side, r) in every_side() {
            for accent in ["primary", "secondary", "tertiary", "error"] {
                let on = get(&r, &format!("on_{accent}_container"));
                let container = get(&r, &format!("{accent}_container"));
                let ratio = contrast(on, container);
                assert!(ratio >= TEXT, "{side}: {accent} at {ratio:.2}");
            }
        }
    }

    /// The palette's faint outline, made to stand out from the surface as a
    /// line must, and kept as it is where it does already.
    #[test]
    fn the_outline_stands_out_as_a_line() {
        for (side, r) in every_side() {
            let (outline, faint) = (get(&r, "outline"), get(&r, "outline_variant"));
            let surface = get(&r, "surface");
            let line = contrast(outline, surface);
            assert!(line >= LINE, "{side}: the outline at {line:.2}");
            if contrast(faint, surface) >= LINE {
                assert_eq!(outline, faint, "{side}");
            }
        }
    }

    /// A side of tonish's own scheme with the terminal colours of
    /// `normal` alone, as the bundled palettes have them.
    fn with_normal(dark: bool, normal: [u32; 8]) -> Palette {
        let scheme = schemes::named(TONISH);
        let mut side = if dark { scheme.dark } else { scheme.light };
        let rgb = |h: u32| Rgba::from_rgb((h >> 16) as u8, (h >> 8) as u8, h as u8, 1.0);
        side.terminal = schemes::Terminal {
            normal: normal.map(|h| Some(rgb(h))),
            ..schemes::Terminal::default()
        };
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
                let (bright_l, normal_l) = (oklch(bright).l, oklch(normal).l);
                let (lighter, darker) = (bright_l > normal_l, bright_l < normal_l);
                assert!(if dark { lighter } else { darker }, "{b} on dark {dark}");
                let ratio = contrast(bright, behind);
                assert!(ratio >= TEXT, "{b} on dark {dark} at {ratio:.2}");
            }
        }
    }

    /// Tonish's sides with their terminal colours left out: its six
    /// colours at their hues, each readable against the terminal's
    /// background, with black and white its dimmer surface and text.
    #[test]
    fn a_side_without_terminal_colours_gets_eight_readable_ones() {
        let scheme = schemes::named(TONISH);
        for (dark, mut side) in [(true, scheme.dark), (false, scheme.light)] {
            side.terminal = schemes::Terminal::default();
            let r = expand(&side, dark);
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
            for (name, want) in NORMAL[1..7].iter().zip(HUES) {
                let (h, _) = hue(get(&r, name));
                assert!((h - want).abs() < 3.0, "{name} at {h:.1}°");
            }
            assert_eq!(get(&r, NORMAL[0]), get(&r, "surface_variant"));
            assert_eq!(get(&r, NORMAL[7]), get(&r, "on_surface_variant"));
        }
    }

    /// A dark side as a palette file, with greys among its terminal
    /// colours: every one it names comes out as it is.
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

    /// Every text role tonish makes, on the role it is made for, both sides
    /// of every scheme tonish has on every machine.
    #[test]
    fn every_text_role_reads_on_its_own_background() {
        let mut pairs = vec![
            ("on_error_container", "error_container"),
            ("on_warning", "warning"),
            ("on_warning_container", "warning_container"),
            ("on_success", "success"),
            ("inverse_on_surface", "inverse_surface"),
        ];
        for [_, _, container, on_container, fixed, dim, on_fixed, on_dim] in ACCENTS {
            pairs.extend([(on_container, container), (on_fixed, fixed), (on_dim, dim)]);
        }
        for (side, r) in every_side() {
            for (text, behind) in &pairs {
                let ratio = contrast(get(&r, text), get(&r, behind));
                assert!(ratio >= TEXT, "{side}: {text} at {ratio:.2}");
            }
        }
    }

    /// Both sides of every scheme tonish has on every machine, and
    /// skwd-wall's light side, whose terminal's yellow and cyan read at
    /// 1.2:1 on its surface: every twin reads on the surface, in its
    /// terminal colour's hue, and is that colour where that reads already.
    #[test]
    fn every_text_twin_reads_on_the_surface_in_its_own_hue() {
        let mut sides = every_side();
        sides.push(("skwd-wall light".into(), expand(&faint_terminal(), false)));
        for (side, r) in &sides {
            let surface = get(r, "surface");
            for (terminal, twin) in TEXT_TWINS {
                let (own, made) = (get(r, terminal), get(r, twin));
                let ratio = contrast(made, surface);
                assert!(ratio >= TEXT, "{side}: {twin} at {ratio:.2}");
                if contrast(own, surface) >= TEXT {
                    assert_eq!(made, own, "{side}: {twin}");
                    continue;
                }
                let ((h, c), (h_own, c_own)) = (hue(made), hue(own));
                // Below this chroma, a byte's rounding turns the hue by
                // more than the few degrees the test allows.
                if c.min(c_own) < 0.03 {
                    continue;
                }
                let turned = (h - h_own).abs().min(360.0 - (h - h_own).abs());
                assert!(turned < 4.0, "{side}: {twin} turned {turned:.1}°");
            }
        }
        let skwd = &sides.last().unwrap().1;
        let hex = |name: &str| {
            let c = get(skwd, name);
            format!("#{:02x}{:02x}{:02x}", c.r, c.g, c.b)
        };
        assert_eq!(hex("terminal_normal_yellow"), "#e1e0ff");
        assert_ne!(hex("text_normal_yellow"), "#e1e0ff");
        assert_eq!(hex("terminal_normal_cyan"), "#f2e2ae");
        assert_ne!(hex("text_normal_cyan"), "#f2e2ae");
    }

    /// The fills are the terminal's own colours, a palette's own where it
    /// has them, rather than an accent, with text that reads on them.
    #[test]
    fn warning_and_success_take_the_terminal_s_yellow_and_green() {
        let mut sides = every_side();
        sides.push(("skwd-wall light".into(), expand(&faint_terminal(), false)));
        for (side, r) in &sides {
            let yellow = get(r, "terminal_normal_yellow");
            let green = get(r, "terminal_normal_green");
            assert_eq!(get(r, "warning"), yellow, "{side}");
            assert_eq!(get(r, "success"), green, "{side}");
            let (container, _) = container(yellow, get(r, "surface"));
            assert_eq!(get(r, "warning_container"), container, "{side}");
        }
        let skwd = expand(&faint_terminal(), false);
        let own = faint_terminal().terminal.normal;
        assert_eq!(Some(get(&skwd, "warning")), own[schemes::YELLOW]);
        assert_eq!(Some(get(&skwd, "success")), own[schemes::GREEN]);
    }

    /// Each surface of the ladder nearer the text than the one below it,
    /// on a dark side, where the text is light, and on a light one alike.
    /// The palette's own container stands among them only where it lies
    /// toward the text from the surface: a palette may give a light side a
    /// container lighter than its surface, away from its dark text, and
    /// keeps it, while the rungs tonish makes still climb.
    #[test]
    fn the_surface_ladder_climbs_toward_the_text() {
        for (side, r) in every_side() {
            let text = get(&r, "on_surface");
            let far = |name: &str| contrast(get(&r, name), text);
            let mut ladder = vec![
                "surface",
                "surface_container_lowest",
                "surface_container_low",
                "surface_container_high",
                "surface_container_highest",
            ];
            if far("surface_container") <= far("surface") {
                ladder.insert(3, "surface_container");
            }
            for names in ladder.windows(2) {
                let (below, above) = (far(names[0]), far(names[1]));
                assert!(below >= above, "{side}: {} below {}", names[1], names[0]);
            }
            let flat = far("surface") <= far("surface_container_highest");
            assert!(!flat, "{side}: the ladder is flat");
        }
    }

    /// The colours a palette names are the scheme's own, which a role of
    /// the same meaning takes as it is.
    #[test]
    fn the_palette_s_own_colours_pass_through_unchanged() {
        let mut sides: Vec<_> = (schemes::read_in(&[], None).into_iter())
            .flat_map(|s| [(s.dark, false), (s.light, true)])
            .collect();
        sides.push((faint_terminal(), true));
        for (palette, light) in sides {
            let r = expand(&palette, !light);
            let k = &palette.keys;
            for (name, own) in [
                ("primary", k.primary),
                ("on_primary", k.on_primary),
                ("secondary", k.secondary),
                ("on_secondary", k.on_secondary),
                ("tertiary", k.tertiary),
                ("on_tertiary", k.on_tertiary),
                ("error", k.error),
                ("on_error", k.on_error),
                ("surface", k.surface),
                ("on_surface", k.on_surface),
                ("surface_container", k.surface_container),
                ("on_surface_variant", k.on_surface_variant),
                ("outline_variant", k.outline_variant),
                ("shadow", k.shadow),
                ("hover", k.hover),
                ("on_hover", k.on_hover),
                ("source_color", k.primary),
                ("surface_tint", k.primary),
                ("background", k.surface),
                ("on_background", k.on_surface),
                ("surface_variant", k.surface_container),
            ] {
                assert_eq!(get(&r, name), own, "{name}");
            }
        }
    }
}
