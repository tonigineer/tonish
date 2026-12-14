//! The templates: the subset of Noctalia's syntax, which is matugen's, that
//! the apps' templates use, `{{colors.<role>.<side>.<form>}}` and
//! `{{mode}}`, with spaces allowed inside the braces, and tonish's own
//! `{{font.family}}` and `{{font.family.css}}`, and the form `decimal`.
//! Blocks and filters are left out, as no template here has one.

use std::fmt;

use renderer::Rgba;

use super::Colours;

/// What keeps a template from filling, as the template has it.
#[derive(Debug, PartialEq)]
pub(super) enum Unfilled {
    /// A token nothing answers to.
    Unknown(String),
    /// What follows a `{{` that is never closed, up to the line's end, cut
    /// to [`START`] characters.
    Unclosed(String),
}

impl fmt::Display for Unfilled {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unknown(token) => write!(f, "nothing answers {{{{{token}}}}}"),
            Self::Unclosed(start) => write!(f, "{{{{{start} is never closed"),
        }
    }
}

/// The most characters of an unclosed token's start that its error shows,
/// enough to tell which it is, where the rest of the template would follow.
const START: usize = 40;

/// `template` with each token replaced: a role's colour, of the side
/// shown (`default`) or of the dark or the light side, as `hex`, `#rrggbb`,
/// `hex_stripped`, `rrggbb`, or `decimal`, `0xrrggbb` as a decimal integer,
/// as LibreOffice writes a colour; the side shown, `dark` or `light`, for
/// `mode`; and `family`, tonish's font, as the settings name it for
/// `font.family`, and as CSS's `font-family` takes it for
/// `font.family.css`.
pub(super) fn fill(template: &str, c: &Colours, family: &str) -> Result<String, Unfilled> {
    let mut out = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(start) = rest.find("{{") {
        out.push_str(&rest[..start]);
        let after = &rest[start + 2..];
        let Some(end) = after.find("}}") else {
            let line = after.lines().next().unwrap_or_default();
            return Err(Unfilled::Unclosed(line.chars().take(START).collect()));
        };
        let token = after[..end].trim();
        let filled = value(token, c, family).ok_or_else(|| Unfilled::Unknown(token.into()))?;
        out.push_str(&filled);
        rest = &after[end + 2..];
    }
    out.push_str(rest);
    Ok(out)
}

fn value(token: &str, c: &Colours, family: &str) -> Option<String> {
    let side = |light: bool| if light { &c.light } else { &c.dark };
    match token {
        "mode" => return Some(if c.shows_light { "light" } else { "dark" }.into()),
        "font.family" => return Some(family.trim().into()),
        "font.family.css" => return Some(css_family(family)),
        _ => {}
    }
    let mut parts = token.split('.');
    let (Some("colors"), Some(role), Some(which), Some(form), None) = (
        parts.next(),
        parts.next(),
        parts.next(),
        parts.next(),
        parts.next(),
    ) else {
        return None;
    };
    let roles = match which {
        "default" => side(c.shows_light),
        "dark" => side(false),
        "light" => side(true),
        _ => return None,
    };
    let colour = roles.get(role)?;
    match form {
        "hex" => Some(format!("#{}", stripped(colour))),
        "hex_stripped" => Some(stripped(colour)),
        "decimal" => {
            let [r, g, b] = [colour.r, colour.g, colour.b].map(u32::from);
            Some((r << 16 | g << 8 | b).to_string())
        }
        _ => None,
    }
}

fn stripped(c: Rgba) -> String {
    format!("{:02x}{:02x}{:02x}", c.r, c.g, c.b)
}

/// `family` as CSS's `font-family` takes it: one of the generic families
/// fontconfig knows too as its keyword, which quoted would name a family
/// called so; fontconfig's own `sans` and `mono` as CSS's names for them,
/// which bare would name a family called so; and any other as a string.
fn css_family(family: &str) -> String {
    let family = family.trim();
    let aliases = [("sans", "sans-serif"), ("mono", "monospace")];
    if let Some((_, css)) = aliases.iter().find(|(a, _)| a.eq_ignore_ascii_case(family)) {
        return (*css).into();
    }
    let generic = ["sans-serif", "serif", "monospace", "system-ui"];
    if generic.iter().any(|g| g.eq_ignore_ascii_case(family)) {
        return family.into();
    }
    let mut out = String::from("'");
    for c in family.chars() {
        match c {
            '\\' | '\'' => {
                out.push('\\');
                out.push(c);
            }
            // CSS refuses a string with a line's end in it.
            c if c.is_control() => out.push_str(&format!("\\{:x} ", u32::from(c))),
            c => out.push(c),
        }
    }
    out.push('\'');
    out
}

#[cfg(test)]
mod tests {
    use super::super::{colours, hex};
    use super::*;

    const FAMILY: &str = "sans-serif";

    /// A generic family as CSS's keyword, which quoted would name a family
    /// called so, and any other as a string CSS reads back as the name.
    #[test]
    fn the_font_family_fills_as_named_and_as_css() {
        let c = colours("Nord");
        let both = |family: &str| {
            let filled = fill("{{font.family}}|{{ font.family.css }}", &c, family).unwrap();
            let (named, css) = filled.split_once('|').unwrap();
            (named.to_owned(), css.to_owned())
        };
        assert_eq!(
            both(" Monaspace Neon "),
            ("Monaspace Neon".into(), "'Monaspace Neon'".into())
        );
        for generic in ["sans-serif", "serif", "monospace", "system-ui", "Monospace"] {
            assert_eq!(both(generic), (generic.into(), generic.into()));
        }
        assert_eq!(both(r"Tom's \ Font").1, r"'Tom\'s \\ Font'");
        assert_eq!(both("Two\nLines").1, r"'Two\a Lines'");
    }

    /// As an `xs:int` of LibreOffice's settings, `0xrrggbb` in decimal:
    /// Rosé Pine's dark surface, `#191724`.
    #[test]
    fn decimal_fills_a_colour_as_libreoffice_writes_it() {
        let c = colours("Rosé Pine");
        assert_eq!(hex(&c, "surface"), "#191724");
        let filled = fill("{{colors.surface.default.decimal}}", &c, FAMILY);
        assert_eq!(filled, Ok("1644324".into()));
        let white = fill(
            "{{colors.on_primary.light.decimal}}",
            &colours("Nord"),
            FAMILY,
        );
        let light = Colours {
            shows_light: true,
            ..colours("Nord")
        };
        let want = u32::from_str_radix(&hex(&light, "on_primary")[1..], 16).unwrap();
        assert_eq!(white, Ok(want.to_string()));
    }

    #[test]
    fn a_template_fills_every_colour_in_both_forms() {
        let mut c = colours("Nord");
        assert_ne!(c.dark.get("surface"), c.light.get("surface"));
        for shows_light in [false, true] {
            c.shows_light = shows_light;
            for role in c.dark.names() {
                let template = format!(
                    "{role}: {{{{colors.{role}.default.hex}}}} \
                     {{{{colors.{role}.dark.hex_stripped}}}} {{{{colors.{role}.light.hex}}}}"
                );
                let shown = hex(&c, role);
                let side = |light| {
                    let c = Colours {
                        shows_light: light,
                        ..c.clone()
                    };
                    hex(&c, role)
                };
                let dark = side(false);
                let want = format!("{role}: {shown} {} {}", &dark[1..], side(true));
                assert_eq!(fill(&template, &c, FAMILY), Ok(want));
            }
            let mode = if shows_light { "light" } else { "dark" };
            assert_eq!(
                fill("mode = {{mode}};", &c, FAMILY),
                Ok(format!("mode = {mode};"))
            );
        }
    }

    #[test]
    fn an_unknown_role_is_an_error_naming_it() {
        let c = colours("Nord");
        for token in [
            "colors.no_such_role.default.hex",
            "colors.primary.dim.hex",
            "colors.primary.default.rgb",
            "colors.primary.default",
            "colors.primary.default.hex.upper",
            "palette.primary",
        ] {
            let template = format!("before {{{{ {token} }}}} after");
            let unknown = fill(&template, &c, FAMILY).unwrap_err();
            assert_eq!(unknown, Unfilled::Unknown(token.into()));
            assert_eq!(
                unknown.to_string(),
                format!("nothing answers {{{{{token}}}}}")
            );
        }
    }

    /// Not the rest of the template, which would follow it into the log,
    /// nor a `}}` that isn't there.
    #[test]
    fn an_unclosed_token_names_only_its_start() {
        let c = colours("Nord");
        let long = "x".repeat(200);
        let template = format!("mode = {{{{mode}}}}\n{{{{ colors.{long}\nbackground #000000\n");
        let unclosed = fill(&template, &c, FAMILY).unwrap_err();
        let start = format!(" colors.{}", "x".repeat(START - 8));
        assert_eq!(unclosed, Unfilled::Unclosed(start.clone()));
        assert_eq!(unclosed.to_string(), format!("{{{{{start} is never closed"));
        assert_eq!(
            fill("a {{mode\r\nb", &c, FAMILY),
            Err(Unfilled::Unclosed("mode".into()))
        );
        assert_eq!(
            fill("a {{", &c, FAMILY),
            Err(Unfilled::Unclosed(String::new()))
        );
    }

    /// Their CSS names, which fontconfig takes too, where bare they would
    /// name a family called so. The name in the settings stays as it is.
    #[test]
    fn fontconfig_s_sans_and_mono_fill_as_css_s_generic_families() {
        let c = colours("Nord");
        let both = |family: &str| {
            let filled = fill("{{font.family}}|{{font.family.css}}", &c, family).unwrap();
            let (named, css) = filled.split_once('|').unwrap();
            (named.to_owned(), css.to_owned())
        };
        assert_eq!(both("sans"), ("sans".into(), "sans-serif".into()));
        assert_eq!(both(" Sans "), ("Sans".into(), "sans-serif".into()));
        assert_eq!(both("mono"), ("mono".into(), "monospace".into()));
        assert_eq!(both("Mono"), ("Mono".into(), "monospace".into()));
        assert_eq!(both("Noto Sans Mono").1, "'Noto Sans Mono'");
    }

    #[test]
    fn spaces_inside_the_braces_are_allowed() {
        let c = colours("Nord");
        let tight = fill("a {{colors.primary.default.hex}} b {{mode}}", &c, FAMILY);
        let spaced = fill(
            "a {{ colors.primary.default.hex  }} b {{  mode }}",
            &c,
            FAMILY,
        );
        assert_eq!(spaced, tight);
        assert_eq!(tight, Ok(format!("a {} b dark", hex(&c, "primary"))));
    }
}
