//! The templates: the subset of Noctalia's syntax, which is matugen's, that
//! the apps' templates use, `{{colors.<role>.<side>.<form>}}` and
//! `{{mode}}`, with spaces allowed inside the braces. Blocks and filters
//! are left out, as no template here has one.

use std::fmt;

use renderer::Rgba;

use super::Colours;

/// A token no colour answers to, as the template has it.
#[derive(Debug, PartialEq)]
pub(super) struct Unknown(pub(super) String);

impl fmt::Display for Unknown {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{{{{{}}}}}", self.0)
    }
}

/// `template` with each token replaced: a role's colour, of the side
/// shown (`default`) or of the dark or the light side, as `hex`, `#rrggbb`,
/// or `hex_stripped`, `rrggbb`; and the side shown, `dark` or `light`, for
/// `mode`.
pub(super) fn fill(template: &str, c: &Colours) -> Result<String, Unknown> {
    let mut out = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(start) = rest.find("{{") {
        out.push_str(&rest[..start]);
        let after = &rest[start + 2..];
        let Some(end) = after.find("}}") else {
            return Err(Unknown(after.into()));
        };
        let token = after[..end].trim();
        out.push_str(&value(token, c).ok_or_else(|| Unknown(token.into()))?);
        rest = &after[end + 2..];
    }
    out.push_str(rest);
    Ok(out)
}

fn value(token: &str, c: &Colours) -> Option<String> {
    let side = |light: bool| if light { &c.light } else { &c.dark };
    if token == "mode" {
        return Some(if c.shows_light { "light" } else { "dark" }.into());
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
        _ => None,
    }
}

fn stripped(c: Rgba) -> String {
    format!("{:02x}{:02x}{:02x}", c.r, c.g, c.b)
}

#[cfg(test)]
mod tests {
    use super::super::{colours, hex};
    use super::*;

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
                assert_eq!(fill(&template, &c), Ok(want));
            }
            let mode = if shows_light { "light" } else { "dark" };
            assert_eq!(fill("mode = {{mode}};", &c), Ok(format!("mode = {mode};")));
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
            let unknown = fill(&template, &c).unwrap_err();
            assert_eq!(unknown, Unknown(token.into()));
            assert_eq!(unknown.to_string(), format!("{{{{{token}}}}}"));
        }
    }

    #[test]
    fn spaces_inside_the_braces_are_allowed() {
        let c = colours("Nord");
        let tight = fill("a {{colors.primary.default.hex}} b {{mode}}", &c);
        let spaced = fill("a {{ colors.primary.default.hex  }} b {{  mode }}", &c);
        assert_eq!(spaced, tight);
        assert_eq!(tight, Ok(format!("a {} b dark", hex(&c, "primary"))));
    }
}
